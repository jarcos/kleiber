use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};

/// Event payload emitted whenever an attached PTY produces terminal output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PtyDataEvent {
    pub session: String,
    pub data: String,
}

/// Event payload emitted when an attached PTY stream exits or detaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PtyExitEvent {
    pub session: String,
}

/// Event payload emitted when an attached CLI agent is waiting for user input or approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PtyNeedsInputEvent {
    pub session: String,
    pub reason: String,
}

struct ActivePty {
    generation: u64,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

/// Thread-safe native PTY manager attaching embedded `xterm.js` panes to persistent `tmux` sessions.
#[derive(Default)]
pub struct PtySessionManager {
    sessions: Arc<Mutex<HashMap<String, ActivePty>>>,
    next_generation: AtomicU64,
}

/// Builds the `tmux` argument list used to attach an interactive PTY client cleanly.
///
/// Option scoping:
/// - `-T clipboard` enables the `Ms` (OSC 52) terminal feature strictly for this attached client.
/// - `status off` and `mouse on` are scoped strictly to `tmux_session` (`-t`).
/// - `escape-time` and `set-clipboard` are server options (`-s`, the only scope tmux provides).
///   tmux's default `set-clipboard external` already emits OSC 52 for copy-mode and
///   `load-buffer -w`, so it is restored only when it is `off`. `on` is deliberately never set:
///   it would let any program in any of the user's sessions write the host clipboard.
pub fn build_tmux_attach_args(tmux_session: &str) -> Vec<String> {
    vec![
        "-u".to_string(),
        "-T".to_string(),
        "clipboard".to_string(),
        "set-option".to_string(),
        "-s".to_string(),
        "escape-time".to_string(),
        "10".to_string(),
        ";".to_string(),
        "if-shell".to_string(),
        "-F".to_string(),
        "#{==:#{set-clipboard},off}".to_string(),
        "set-option -s set-clipboard external".to_string(),
        ";".to_string(),
        "set-option".to_string(),
        "-t".to_string(),
        tmux_session.to_string(),
        "status".to_string(),
        "off".to_string(),
        ";".to_string(),
        "set-option".to_string(),
        "-t".to_string(),
        tmux_session.to_string(),
        "mouse".to_string(),
        "on".to_string(),
        ";".to_string(),
        "attach-session".to_string(),
        "-t".to_string(),
        tmux_session.to_string(),
    ]
}

impl PtySessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a native PTY directly to a persistent `tmux` session (without killing the session on detach).
    pub fn attach_tmux(
        &self,
        tmux_session: &str,
        cols: u16,
        rows: u16,
        on_data: Arc<dyn Fn(String) + Send + Sync>,
        on_exit: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), String> {
        let args = build_tmux_attach_args(tmux_session);
        self.attach_command(tmux_session, "tmux", &args, cols, rows, on_data, on_exit)
    }

    /// Spawns any command inside a native PTY and streams output via callbacks.
    #[allow(clippy::too_many_arguments)]
    pub fn attach_command(
        &self,
        session_key: &str,
        program: &str,
        args: &[String],
        cols: u16,
        rows: u16,
        on_data: Arc<dyn Fn(String) + Send + Sync>,
        on_exit: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), String> {
        self.attach_command_with_env(
            session_key,
            program,
            args,
            &[],
            cols,
            rows,
            on_data,
            on_exit,
        )
    }

    /// Spawns any command with explicit environment overrides inside a native PTY.
    #[allow(clippy::too_many_arguments)]
    pub fn attach_command_with_env(
        &self,
        session_key: &str,
        program: &str,
        args: &[String],
        env: &[(String, String)],
        cols: u16,
        rows: u16,
        on_data: Arc<dyn Fn(String) + Send + Sync>,
        on_exit: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), String> {
        self.detach(session_key);

        let safe_cols = cols.clamp(40, 240);
        let safe_rows = rows.clamp(12, 120);
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: safe_rows,
                cols: safe_cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("failed to open PTY: {e}"))?;

        let mut cmd = CommandBuilder::new(program);
        for arg in args {
            cmd.arg(arg);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("LANG", "en_US.UTF-8");
        cmd.env("LC_ALL", "en_US.UTF-8");
        for (key, value) in env {
            cmd.env(key, value);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("failed to spawn '{program}' in PTY: {e}"))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("failed to clone PTY reader: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("failed to take PTY writer: {e}"))?;

        let generation = self.next_generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut guard = self.sessions.lock().unwrap();
            guard.insert(
                session_key.to_string(),
                ActivePty {
                    generation,
                    master: pair.master,
                    writer,
                    child,
                },
            );
        }

        let sessions_ref = Arc::clone(&self.sessions);
        let key_owned = session_key.to_string();
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let mut pending: Vec<u8> = Vec::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        pending.extend_from_slice(&buf[..n]);
                        let chunk = drain_valid_utf8(&mut pending);
                        if !chunk.is_empty() {
                            on_data(chunk);
                        }
                    }
                    Err(_) => break,
                }
            }
            if !pending.is_empty() {
                on_data(String::from_utf8_lossy(&pending).to_string());
            }
            let mut guard = sessions_ref.lock().unwrap();
            let is_current = guard
                .get(&key_owned)
                .is_some_and(|active| active.generation == generation);
            if is_current {
                guard.remove(&key_owned);
                drop(guard);
                on_exit();
            }
        });

        Ok(())
    }

    pub fn write(&self, session_key: &str, data: &str) -> Result<(), String> {
        let mut guard = self.sessions.lock().unwrap();
        let active = guard
            .get_mut(session_key)
            .ok_or_else(|| format!("terminal '{session_key}' is not attached"))?;
        active
            .writer
            .write_all(data.as_bytes())
            .and_then(|_| active.writer.flush())
            .map_err(|e| format!("failed to write to PTY: {e}"))
    }

    pub fn resize(&self, session_key: &str, cols: u16, rows: u16) -> Result<(), String> {
        let guard = self.sessions.lock().unwrap();
        let active = guard
            .get(session_key)
            .ok_or_else(|| format!("terminal '{session_key}' is not attached"))?;
        active
            .master
            .resize(PtySize {
                rows: rows.clamp(12, 120),
                cols: cols.clamp(40, 240),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("failed to resize PTY: {e}"))
    }

    pub fn is_attached(&self, session_key: &str) -> bool {
        self.sessions.lock().unwrap().contains_key(session_key)
    }

    pub fn detach(&self, session_key: &str) {
        if let Some(mut active) = self.sessions.lock().unwrap().remove(session_key) {
            let _ = active.child.kill();
        }
    }
}

/// Drains valid leading UTF-8 bytes from a streaming buffer, preserving trailing incomplete sequences.
fn drain_valid_utf8(buf: &mut Vec<u8>) -> String {
    match std::str::from_utf8(buf) {
        Ok(valid) => {
            let out = valid.to_string();
            buf.clear();
            out
        }
        Err(err) => {
            let valid_up_to = err.valid_up_to();
            let mut out = String::from_utf8_lossy(&buf[..valid_up_to]).to_string();
            match err.error_len() {
                Some(invalid_len) => {
                    out.push('\u{FFFD}');
                    buf.drain(..valid_up_to + invalid_len);
                }
                None => {
                    buf.drain(..valid_up_to);
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::*;

    #[test]
    fn drains_split_multibyte_utf8_cleanly() {
        let mut buf = vec![0xE2, 0x9C]; // incomplete '✓'
        assert_eq!(drain_valid_utf8(&mut buf), "");
        assert_eq!(buf.len(), 2);

        buf.push(0x93); // completes '✓'
        assert_eq!(drain_valid_utf8(&mut buf), "✓");
        assert!(buf.is_empty());

        let mut bad = vec![b'a', 0xFF, b'b'];
        let first = drain_valid_utf8(&mut bad);
        assert!(first.contains('a'));
        assert!(first.contains('\u{FFFD}'));
        assert_eq!(drain_valid_utf8(&mut bad), "b");
    }

    #[test]
    fn spawns_writes_resizes_and_detaches_real_pty_session() {
        let mgr = PtySessionManager::new();
        let output = Arc::new(Mutex::new(String::new()));
        let exited = Arc::new(AtomicBool::new(false));
        let out_clone = Arc::clone(&output);
        let exit_clone = Arc::clone(&exited);

        mgr.attach_command_with_env(
            "test-pty",
            "sh",
            &[
                "-c".into(),
                "printf 'ready:%s\\n' \"$KLEIBER_PTY_ENV\"; read line; printf 'echo:%s\\n' \"$line\""
                    .into(),
            ],
            &[("KLEIBER_PTY_ENV".into(), "ok".into())],
            80,
            24,
            Arc::new(move |chunk| out_clone.lock().unwrap().push_str(&chunk)),
            Arc::new(move || exit_clone.store(true, Ordering::SeqCst)),
        )
        .unwrap();

        mgr.resize("test-pty", 100, 30).unwrap();
        mgr.write("test-pty", "kleiber\n").unwrap();

        for _ in 0..40 {
            if output.lock().unwrap().contains("echo:kleiber") && exited.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }

        let captured = output.lock().unwrap().clone();
        assert!(captured.contains("ready:ok"), "captured={captured:?}");
        assert!(captured.contains("echo:kleiber"), "captured={captured:?}");
        assert!(mgr.write("missing-pty", "x").is_err());
        assert!(mgr.resize("missing-pty", 80, 24).is_err());
        mgr.detach("test-pty");

        // Exercise attach_command wrapper cleanly.
        let quick = Arc::new(Mutex::new(String::new()));
        let quick_out = Arc::clone(&quick);
        mgr.attach_command(
            "test-pty-simple",
            "sh",
            &["-c".into(), "printf 'simple\\n'".into()],
            80,
            24,
            Arc::new(move |chunk| quick_out.lock().unwrap().push_str(&chunk)),
            Arc::new(|| {}),
        )
        .unwrap();
        for _ in 0..20 {
            if quick.lock().unwrap().contains("simple") {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        assert!(quick.lock().unwrap().contains("simple"));
        mgr.detach("test-pty-simple");

        let tmux_args = build_tmux_attach_args("kleiber-s1");
        assert_eq!(tmux_args.first().map(String::as_str), Some("-u"));
        assert!(tmux_args.contains(&"escape-time".to_string()));
        assert!(tmux_args.contains(&"attach-session".to_string()));
        assert!(tmux_args.contains(&"kleiber-s1".to_string()));
    }

    #[test]
    fn configures_tmux_attach_for_osc52_clipboard_and_session_scoped_mouse() {
        let args = build_tmux_attach_args("kleiber-s1");
        let joined = args.join(" ");
        assert!(
            joined.starts_with("-u -T clipboard "),
            "client-scoped clipboard terminal feature missing: {joined}"
        );
        assert!(
            args.windows(4).any(|w| w
                == [
                    "if-shell",
                    "-F",
                    "#{==:#{set-clipboard},off}",
                    "set-option -s set-clipboard external",
                ]),
            "OSC 52 emission must be restored only when it is disabled: {joined}"
        );
        assert!(
            !joined.contains("set-clipboard on"),
            "must not let other sessions' programs write the clipboard: {joined}"
        );
        assert!(
            joined.contains("set-option -t kleiber-s1 status off"),
            "status off must stay scoped to Kleiber session: {joined}"
        );
        assert!(
            joined.contains("set-option -t kleiber-s1 mouse on"),
            "mouse on must stay scoped to Kleiber session: {joined}"
        );
        assert!(
            !args.contains(&"-g".to_string()),
            "must never mutate global (-g) session/window options: {joined}"
        );
        assert!(
            joined.ends_with("attach-session -t kleiber-s1"),
            "must attach to target session at end: {joined}"
        );
    }

    /// Attaches through `build_tmux_attach_args` to an isolated tmux server whose
    /// `set-clipboard` starts at `initial`, returning the client output after `act`.
    fn attach_isolated_tmux(
        label: &str,
        initial: &str,
        pane_command: &str,
        expected: &str,
        act: impl Fn(&PtySessionManager),
    ) -> Option<(String, String, String)> {
        use std::process::Command;

        Command::new("tmux").arg("-V").output().ok()?;
        let socket = format!("kleiber-osc52-{label}-{}", std::process::id());
        let tmux = |args: &[&str]| {
            let mut full = vec!["-L", socket.as_str(), "-f", "/dev/null"];
            full.extend_from_slice(args);
            let out = Command::new("tmux").args(full).output().expect("run tmux");
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        let _ = tmux(&["kill-server"]);
        tmux(&["new-session", "-d", "-s", "user-other", "sleep 20"]);
        tmux(&["set-option", "-s", "set-clipboard", initial]);
        tmux(&["new-session", "-d", "-s", "kleiber-s1", pane_command]);

        let mgr = PtySessionManager::new();
        let output = Arc::new(Mutex::new(String::new()));
        let out_clone = Arc::clone(&output);
        let mut args = vec!["-L".to_string(), socket.clone()];
        args.extend(build_tmux_attach_args("kleiber-s1"));
        mgr.attach_command(
            label,
            "tmux",
            &args,
            80,
            24,
            Arc::new(move |chunk| out_clone.lock().unwrap().push_str(&chunk)),
            Arc::new(|| {}),
        )
        .unwrap();

        let wait_for = |needle: &str| {
            for _ in 0..60 {
                if output.lock().unwrap().contains(needle) {
                    break;
                }
                thread::sleep(Duration::from_millis(30));
            }
        };
        wait_for("ready");
        act(&mgr);
        wait_for(expected);

        let captured = output.lock().unwrap().clone();
        let server = tmux(&["show-options", "-s", "set-clipboard"]);
        let other = tmux(&["show-options", "-t", "user-other"]);
        mgr.detach(label);
        let _ = tmux(&["kill-server"]);
        Some((captured, server.trim().to_string(), other))
    }

    fn drag_first_row(mgr: &PtySessionManager, session: &str) {
        for event in ["\x1b[<0;1;1M", "\x1b[<32;20;1M", "\x1b[<0;20;1m"] {
            mgr.write(session, event).unwrap();
            thread::sleep(Duration::from_millis(60));
        }
    }

    // "ready café 🚀" in UTF-8 base64.
    const DRAGGED_OSC52: &str = "\x1b]52;;cmVhZHkgY2Fmw6kg8J+agA==\x07";
    const DRAG_PANE: &str = "printf 'ready café 🚀\\n'; sleep 20";

    #[test]
    fn emits_osc52_on_mouse_drag_without_touching_other_sessions() {
        let Some((output, server, other)) =
            attach_isolated_tmux("drag", "external", DRAG_PANE, DRAGGED_OSC52, |mgr| {
                drag_first_row(mgr, "drag")
            })
        else {
            return;
        };
        assert!(output.contains(DRAGGED_OSC52), "no OSC 52 in: {output:?}");
        assert_eq!(server, "set-clipboard external");
        assert!(
            !other.contains("mouse on") && !other.contains("status off"),
            "Kleiber session options leaked into user-other: {other}"
        );
    }

    #[test]
    fn restores_osc52_emission_when_the_server_disabled_it() {
        let Some((output, server, _)) =
            attach_isolated_tmux("off", "off", DRAG_PANE, DRAGGED_OSC52, |mgr| {
                drag_first_row(mgr, "off")
            })
        else {
            return;
        };
        assert!(output.contains(DRAGGED_OSC52), "no OSC 52 in: {output:?}");
        assert_eq!(server, "set-clipboard external");
    }

    #[test]
    fn forwards_copies_made_by_mouse_capturing_tuis_through_load_buffer() {
        // Full-screen agent TUIs own the drag and copy with `tmux load-buffer -w`.
        // The pane waits for a key so the client is attached before it copies.
        let pane = "printf 'ready\\n'; read _; printf 'from tui' | tmux load-buffer -w -; sleep 20";
        let expected = "\x1b]52;;ZnJvbSB0dWk=\x07";
        let Some((output, server, _)) =
            attach_isolated_tmux("tui", "external", pane, expected, |mgr| {
                mgr.write("tui", "\r").unwrap();
            })
        else {
            return;
        };
        assert!(output.contains(expected), "no OSC 52 in: {output:?}");
        assert_eq!(server, "set-clipboard external");
    }

    #[test]
    fn keeps_a_server_that_already_allows_clipboard_writes() {
        let Some((_, server, _)) = attach_isolated_tmux("on", "on", DRAG_PANE, "ready", |_| {})
        else {
            return;
        };
        assert_eq!(server, "set-clipboard on");
    }

    #[test]
    fn defaults_pty_locale_and_guards_rapid_reattach() {
        let mgr = PtySessionManager::new();

        // Finder-launched processes omit LANG/LC_ALL; PTY must default them to UTF-8.
        let locale_out = Arc::new(Mutex::new(String::new()));
        let locale_clone = Arc::clone(&locale_out);
        mgr.attach_command(
            "test-pty-locale",
            "sh",
            &[
                "-c".into(),
                "printf 'lang=%s|lc=%s\\n' \"$LANG\" \"$LC_ALL\"".into(),
            ],
            80,
            24,
            Arc::new(move |chunk| locale_clone.lock().unwrap().push_str(&chunk)),
            Arc::new(|| {}),
        )
        .unwrap();
        for _ in 0..20 {
            if locale_out.lock().unwrap().contains("UTF-8") {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let locale_captured = locale_out.lock().unwrap().clone();
        assert!(
            locale_captured.contains("lang=en_US.UTF-8") || locale_captured.contains("UTF-8"),
            "locale_captured={locale_captured:?}"
        );
        assert!(
            locale_captured.contains("lc=en_US.UTF-8") || locale_captured.contains("UTF-8"),
            "locale_captured={locale_captured:?}"
        );
        mgr.detach("test-pty-locale");

        // Rapid re-attach on the same key must never let the superseded reader evict the new session.
        let stale_exits = Arc::new(AtomicU64::new(0));
        let stale_flag = Arc::clone(&stale_exits);
        mgr.attach_command(
            "reattach-key",
            "sh",
            &["-c".into(), "sleep 5".into()],
            80,
            24,
            Arc::new(|_| {}),
            Arc::new(move || {
                stale_flag.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .unwrap();
        mgr.attach_command(
            "reattach-key",
            "sh",
            &["-c".into(), "sleep 5".into()],
            80,
            24,
            Arc::new(|_| {}),
            Arc::new(|| {}),
        )
        .unwrap();
        thread::sleep(Duration::from_millis(120));
        assert_eq!(stale_exits.load(Ordering::SeqCst), 0);
        assert!(mgr.resize("reattach-key", 90, 30).is_ok());
        mgr.detach("reattach-key");
    }

    #[test]
    fn isolates_two_concurrent_pty_sessions_and_detaches_independently() {
        let mgr = PtySessionManager::new();
        let out_a = Arc::new(Mutex::new(String::new()));
        let out_b = Arc::new(Mutex::new(String::new()));
        let out_a_clone = Arc::clone(&out_a);
        let out_b_clone = Arc::clone(&out_b);

        mgr.attach_command(
            "pty-a",
            "sh",
            &[
                "-c".into(),
                "read line; printf 'A:%s\\n' \"$line\"; sleep 2".into(),
            ],
            80,
            24,
            Arc::new(move |chunk| out_a_clone.lock().unwrap().push_str(&chunk)),
            Arc::new(|| {}),
        )
        .unwrap();
        mgr.attach_command(
            "pty-b",
            "sh",
            &[
                "-c".into(),
                "read line; printf 'B:%s\\n' \"$line\"; sleep 2".into(),
            ],
            80,
            24,
            Arc::new(move |chunk| out_b_clone.lock().unwrap().push_str(&chunk)),
            Arc::new(|| {}),
        )
        .unwrap();

        assert!(mgr.is_attached("pty-a"));
        assert!(mgr.is_attached("pty-b"));

        mgr.write("pty-a", "alpha\n").unwrap();
        mgr.write("pty-b", "beta\n").unwrap();

        for _ in 0..40 {
            if out_a.lock().unwrap().contains("A:alpha") && out_b.lock().unwrap().contains("B:beta")
            {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }

        let captured_a = out_a.lock().unwrap().clone();
        let captured_b = out_b.lock().unwrap().clone();
        assert!(captured_a.contains("A:alpha"), "a={captured_a:?}");
        assert!(!captured_a.contains("beta"), "a leaked b: {captured_a:?}");
        assert!(captured_b.contains("B:beta"), "b={captured_b:?}");
        assert!(!captured_b.contains("alpha"), "b leaked a: {captured_b:?}");

        // Detaching pty-a leaves pty-b attached and resizable.
        mgr.detach("pty-a");
        assert!(!mgr.is_attached("pty-a"));
        assert!(mgr.is_attached("pty-b"));
        assert!(mgr.resize("pty-b", 100, 30).is_ok());
        mgr.detach("pty-b");
        assert!(!mgr.is_attached("pty-b"));
    }
}
