use std::collections::HashMap;
use std::io::{Read, Write};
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

struct ActivePty {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

/// Thread-safe native PTY manager attaching embedded `xterm.js` panes to persistent `tmux` sessions.
#[derive(Default)]
pub struct PtySessionManager {
    sessions: Arc<Mutex<HashMap<String, ActivePty>>>,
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
        let args = vec![
            "set-option".to_string(),
            "-s".to_string(),
            "escape-time".to_string(),
            "10".to_string(),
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
        ];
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

        {
            let mut guard = self.sessions.lock().unwrap();
            guard.insert(
                session_key.to_string(),
                ActivePty {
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
            sessions_ref.lock().unwrap().remove(&key_owned);
            on_exit();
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

        mgr.attach_command(
            "test-pty",
            "sh",
            &[
                "-c".into(),
                "printf 'ready\\n'; read line; printf 'echo:%s\\n' \"$line\"".into(),
            ],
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
        assert!(captured.contains("ready"), "captured={captured:?}");
        assert!(captured.contains("echo:kleiber"), "captured={captured:?}");
        assert!(mgr.write("missing-pty", "x").is_err());
        assert!(mgr.resize("missing-pty", 80, 24).is_err());
        mgr.detach("test-pty");
    }
}
