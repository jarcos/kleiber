use std::path::Path;
use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, SessionLivenessProbe};
use crate::domain::session::validate_external_url;
use crate::infrastructure::agents::executor::{
    shell_quote, ProcessExecutor, SystemProcessExecutor,
};
use crate::infrastructure::config::{expand_user_path, PreferredTerminal};
use crate::infrastructure::shell_env::UTF8_PANE_GUARD;

const ALLOWED_SPECIAL_KEYS: &[&str] = &[
    "Up", "Down", "Left", "Right", "Enter", "Escape", "Tab", "BTab", "BSpace", "Space", "C-c",
    "C-d", "C-l", "PageUp", "PageDown",
];

/// Sanitizes a session id for safe use as a `tmux` session name.
pub fn tmux_session_name(session_id: &str) -> String {
    let clean: String = session_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("kleiber-{clean}")
}

/// Longest pane command passed to tmux inline; longer ones go through a launch script.
const MAX_INLINE_PANE_COMMAND: usize = 8_000;

/// Writes `command` to a private, single-use script that deletes itself when the pane starts.
fn write_launch_script(tmux_name: &str, command: &str) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

    let dir = std::env::temp_dir().join("kleiber-launch");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let path = dir.join(format!("{tmux_name}.sh"));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)?;
    // The shell keeps reading the open file after it is unlinked.
    write!(file, "rm -f -- \"$0\"\nexec {command}\n")?;
    Ok(path)
}

/// Wraps an agent command specification inside a detached `tmux new-session` command.
pub fn wrap_in_tmux_command(
    session_id: &str,
    inner: &AgentCommandSpec,
) -> (String, AgentCommandSpec) {
    let name = tmux_session_name(session_id);
    let mut shell_cmd = Vec::new();
    for (k, v) in &inner.env {
        shell_cmd.push(format!("{k}={}", shell_quote(v)));
    }
    shell_cmd.push(shell_quote(&inner.program));
    for arg in &inner.args {
        shell_cmd.push(shell_quote(arg));
    }
    // `/bin/sh` keeps the guard independent of the user's `default-shell` (fish, csh, ...).
    let mut joined = format!(
        "/bin/sh -c {} kleiber {}",
        shell_quote(UTF8_PANE_GUARD),
        shell_cmd.join(" ")
    );
    // tmux refuses commands near 16 KB ("command too long"), which a long brief reaches.
    if joined.len() > MAX_INLINE_PANE_COMMAND {
        if let Ok(script) = write_launch_script(&name, &joined) {
            joined = format!("/bin/sh {}", shell_quote(&script.display().to_string()));
        }
    }

    let expanded_dir = expand_user_path(&inner.working_dir).display().to_string();
    let args = vec![
        "new-session".to_string(),
        "-d".to_string(),
        "-x".to_string(),
        "120".to_string(),
        "-y".to_string(),
        "36".to_string(),
        "-s".to_string(),
        name.clone(),
        "-c".to_string(),
        expanded_dir.clone(),
        joined,
        ";".to_string(),
        "set-option".to_string(),
        "-t".to_string(),
        name.clone(),
        "remain-on-exit".to_string(),
        "on".to_string(),
    ];

    let spec = AgentCommandSpec {
        program: "tmux".to_string(),
        args,
        env: vec![],
        working_dir: expanded_dir,
        command_preview: format!("tmux new-session -d -s {name} -- {}", inner.command_preview),
    };
    (name, spec)
}

/// Captures the visible terminal buffer of a running Conductor `tmux` session,
/// joining wrapped lines (`-J`) so long URLs remain intact and clickable.
pub fn capture_tmux_pane(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
) -> Result<String, String> {
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec![
            "capture-pane".into(),
            "-p".into(),
            "-J".into(),
            "-t".into(),
            tmux_session.to_string(),
            "-S".into(),
            "-200".into(),
        ],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux capture-pane -p -J -t {tmux_session}"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "tmux capture-pane failed ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(out.stdout)
}

/// Sends a line of user input followed by Enter to a running Conductor `tmux` session.
pub fn send_tmux_keys(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
    input: &str,
) -> Result<(), String> {
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec![
            "send-keys".into(),
            "-l".into(),
            "-t".into(),
            tmux_session.to_string(),
            "--".into(),
            input.to_string(),
            ";".into(),
            "send-keys".into(),
            "-t".into(),
            tmux_session.to_string(),
            "Enter".into(),
        ],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux send-keys -l -t {tmux_session}"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "tmux send-keys failed ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

/// Sends raw literal text (e.g. typed keystrokes or pasted codes) without pressing Enter.
pub fn send_tmux_literal(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
    text: &str,
) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec![
            "send-keys".into(),
            "-l".into(),
            "-t".into(),
            tmux_session.to_string(),
            "--".into(),
            text.to_string(),
        ],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux send-keys -l -t {tmux_session}"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "tmux send-literal failed ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

/// Sends an interactive TUI control key (`Up`, `Down`, `Enter`, `Escape`, `Tab`, `C-c`, etc.).
pub fn send_tmux_special_key(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
    key: &str,
) -> Result<(), String> {
    if !ALLOWED_SPECIAL_KEYS.contains(&key) {
        return Err(format!("unsupported terminal key '{key}'"));
    }
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec![
            "send-keys".into(),
            "-t".into(),
            tmux_session.to_string(),
            key.to_string(),
        ],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux send-keys -t {tmux_session} {key}"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "tmux key '{key}' failed ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

/// Resizes a detached Conductor `tmux` window to match Kleiber's embedded terminal viewport.
pub fn resize_tmux_window(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let safe_cols = cols.clamp(40, 240);
    let safe_rows = rows.clamp(12, 120);
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec![
            "resize-window".into(),
            "-t".into(),
            tmux_session.to_string(),
            "-x".into(),
            safe_cols.to_string(),
            "-y".into(),
            safe_rows.to_string(),
        ],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!(
            "tmux resize-window -t {tmux_session} -x {safe_cols} -y {safe_rows}"
        ),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "tmux resize-window failed ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

/// Terminates a detached `tmux` session cleanly when its task is closed.
pub fn kill_tmux_session(executor: &dyn ProcessExecutor, tmux_session: &str) -> Result<(), String> {
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec!["kill-session".into(), "-t".into(), tmux_session.to_string()],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux kill-session -t {tmux_session}"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "tmux kill-session failed ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

/// Returns true when the given detached `tmux` session still exists in the active tmux server.
pub fn is_tmux_session_alive(executor: &dyn ProcessExecutor, tmux_session: &str) -> bool {
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec!["has-session".into(), "-t".into(), tmux_session.to_string()],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux has-session -t {tmux_session}"),
    };
    executor.execute(&spec).is_ok_and(|out| out.exit_code == 0)
}

/// Returns true when the pane command inside a `tmux` session has exited (`pane_dead == 1`).
pub fn is_tmux_pane_dead(executor: &dyn ProcessExecutor, tmux_session: &str) -> bool {
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec![
            "display-message".into(),
            "-p".into(),
            "-t".into(),
            tmux_session.to_string(),
            "#{pane_dead}".into(),
        ],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux display-message -p -t {tmux_session} #{{pane_dead}}"),
    };
    executor
        .execute(&spec)
        .is_ok_and(|out| out.exit_code == 0 && out.stdout.trim() == "1")
}

/// Infrastructure adapter probing `tmux` session liveness behind `SessionLivenessProbe`.
pub struct TmuxLivenessProbe {
    executor: Arc<dyn ProcessExecutor>,
}

impl TmuxLivenessProbe {
    pub fn system() -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor))
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

impl SessionLivenessProbe for TmuxLivenessProbe {
    fn is_tmux_session_alive(&self, tmux_session: &str) -> bool {
        is_tmux_session_alive(self.executor.as_ref(), tmux_session)
    }

    fn is_tmux_pane_dead(&self, tmux_session: &str) -> bool {
        is_tmux_pane_dead(self.executor.as_ref(), tmux_session)
    }

    fn capture_tmux_pane(&self, tmux_session: &str) -> Result<String, String> {
        capture_tmux_pane(self.executor.as_ref(), tmux_session)
    }
}

/// Opens a validated `http://` or `https://` URL in the user's default OS browser.
pub fn open_external_url(executor: &dyn ProcessExecutor, raw_url: &str) -> Result<(), String> {
    let safe_url = validate_external_url(raw_url)?;
    let spec = AgentCommandSpec {
        program: "open".into(),
        args: vec![safe_url.clone()],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("open {safe_url}"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "failed to open URL ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

/// Resolves `PreferredTerminal::Auto` by detecting installed macOS terminal emulators.
pub fn resolve_terminal_app(preferred: PreferredTerminal) -> PreferredTerminal {
    if preferred != PreferredTerminal::Auto {
        return preferred;
    }
    if Path::new("/Applications/iTerm.app").exists() {
        PreferredTerminal::Iterm
    } else if Path::new("/Applications/Ghostty.app").exists() {
        PreferredTerminal::Ghostty
    } else if Path::new("/Applications/Warp.app").exists() {
        PreferredTerminal::Warp
    } else {
        PreferredTerminal::Terminal
    }
}

/// Builds the OS command to attach an external terminal window to a `tmux` session.
pub fn build_open_terminal_command(
    tmux_session: &str,
    preferred: PreferredTerminal,
) -> AgentCommandSpec {
    let target = resolve_terminal_app(preferred);
    let safe = shell_quote(tmux_session);
    match target {
        PreferredTerminal::Iterm => {
            let script = format!(
                "tell application \"iTerm\"\nactivate\ncreate window with default profile command \"tmux attach -t {safe}\"\nend tell"
            );
            AgentCommandSpec {
                program: "osascript".into(),
                args: vec!["-e".into(), script],
                env: vec![],
                working_dir: ".".into(),
                command_preview: format!("osascript -e 'iTerm: tmux attach -t {safe}'"),
            }
        }
        PreferredTerminal::Ghostty => AgentCommandSpec {
            program: "open".into(),
            args: vec![
                "-a".into(),
                "Ghostty".into(),
                "--args".into(),
                "-e".into(),
                "tmux".into(),
                "attach".into(),
                "-t".into(),
                tmux_session.to_string(),
            ],
            env: vec![],
            working_dir: ".".into(),
            command_preview: format!("open -a Ghostty --args -e tmux attach -t {safe}"),
        },
        PreferredTerminal::Warp => {
            let script = format!(
                "tell application \"Warp\"\nactivate\nend tell\ndelay 0.3\ntell application \"System Events\" to keystroke \"tmux attach -t {safe}\" & return"
            );
            AgentCommandSpec {
                program: "osascript".into(),
                args: vec!["-e".into(), script],
                env: vec![],
                working_dir: ".".into(),
                command_preview: format!("osascript -e 'Warp: tmux attach -t {safe}'"),
            }
        }
        PreferredTerminal::Terminal | PreferredTerminal::Auto => {
            let script = format!(
                "tell application \"Terminal\"\nactivate\ndo script \"tmux attach -t {safe}\"\nend tell"
            );
            AgentCommandSpec {
                program: "osascript".into(),
                args: vec!["-e".into(), script],
                env: vec![],
                working_dir: ".".into(),
                command_preview: format!("osascript -e 'Terminal: tmux attach -t {safe}'"),
            }
        }
    }
}

/// Opens the user's preferred external terminal attached directly to a Conductor `tmux` session.
pub fn open_tmux_in_terminal(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
    preferred: PreferredTerminal,
) -> Result<(), String> {
    let spec = build_open_terminal_command(tmux_session, preferred);
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "failed to open external terminal for tmux session ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct FakeExec {
        exit_code: i32,
        stdout: String,
        stderr: String,
    }
    impl ProcessExecutor for FakeExec {
        fn execute(&self, _: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            Ok(ProcessOutput {
                exit_code: self.exit_code,
                stdout: self.stdout.clone(),
                stderr: self.stderr.clone(),
            })
        }
    }

    /// Launches a pane through `wrap_in_tmux_command` on an isolated, already running tmux
    /// server that was started with only `server_env` as locale, and reports what the pane sees.
    fn pane_locale(label: &str, server_env: &[(&str, &str)]) -> Option<String> {
        use std::process::Command;
        use std::time::Duration;

        Command::new("tmux").arg("-V").output().ok()?;
        let socket = format!("kleiber-locale-{label}-{}", std::process::id());
        let report = std::env::temp_dir().join(&socket);
        let _ = std::fs::remove_file(&report);
        let tmux = |args: &[String]| {
            let status = Command::new("tmux")
                .env_clear()
                .env("PATH", std::env::var("PATH").unwrap_or_default())
                .envs(server_env.iter().copied())
                .args(["-L", socket.as_str(), "-f", "/dev/null"])
                .args(args)
                .status()
                .expect("run tmux");
            assert!(status.success(), "tmux {args:?} failed");
        };
        tmux(&["new-session", "-d", "-s", "pre-existing", "sleep 20"].map(String::from));

        let inner = AgentCommandSpec {
            program: "sh".into(),
            args: vec![
                "-c".into(),
                "printf '%s|%s|%s|%s|%s' \"$(locale charmap)\" \"$LANG\" \"$LC_ALL\" \
                 \"$LC_CTYPE\" \"$KLEIBER_X\" > \"$1.tmp\"; mv \"$1.tmp\" \"$1\""
                    .into(),
                "sh".into(),
                report.display().to_string(),
            ],
            env: vec![("KLEIBER_X".into(), "it's set".into())],
            working_dir: std::env::temp_dir().display().to_string(),
            command_preview: "sh".into(),
        };
        tmux(&wrap_in_tmux_command(label, &inner).1.args);
        for _ in 0..100 {
            if report.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let seen = std::fs::read_to_string(&report).expect("pane wrote its locale");
        let _ = std::fs::remove_file(&report);
        tmux(&["kill-server".to_string()]);
        Some(seen)
    }

    #[test]
    fn launches_briefs_too_long_for_a_tmux_command_through_a_self_deleting_script() {
        use std::process::Command;
        use std::time::Duration;

        if Command::new("tmux").arg("-V").output().is_err() {
            return;
        }
        let socket = format!("kleiber-long-{}", std::process::id());
        let report = std::env::temp_dir().join(&socket);
        let _ = std::fs::remove_file(&report);
        let brief = format!(
            "# Brief with 'quotes' and \"$HOME\" ñ\n{}",
            "x".repeat(40_000)
        );
        let inner = AgentCommandSpec {
            program: "sh".into(),
            args: vec![
                "-c".into(),
                "printf '%s' \"$1\" > \"$2.tmp\"; mv \"$2.tmp\" \"$2\"".into(),
                "sh".into(),
                brief.clone(),
                report.display().to_string(),
            ],
            env: vec![],
            working_dir: std::env::temp_dir().display().to_string(),
            command_preview: "sh".into(),
        };
        let (name, wrapped) = wrap_in_tmux_command(&socket, &inner);
        let total: usize = wrapped.args.iter().map(String::len).sum();
        assert!(total < MAX_INLINE_PANE_COMMAND, "{total} bytes reach tmux");
        let script = std::env::temp_dir()
            .join("kleiber-launch")
            .join(format!("{name}.sh"));
        assert!(script.exists());

        let tmux = |args: &[String]| {
            Command::new("tmux")
                .args(["-L", socket.as_str(), "-f", "/dev/null"])
                .args(args)
                .status()
                .expect("run tmux")
        };
        assert!(tmux(&wrapped.args).success());
        for _ in 0..100 {
            if report.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let seen = std::fs::read_to_string(&report).expect("pane received the brief");
        let _ = std::fs::remove_file(&report);
        tmux(&["kill-server".to_string()]);
        assert_eq!(seen, brief);
        assert!(!script.exists(), "the launch script removes itself");

        // Short commands stay inline and leave no script behind.
        let short = AgentCommandSpec {
            args: vec!["--model".into(), "sonnet".into()],
            ..inner
        };
        let (short_name, inline) = wrap_in_tmux_command("short-one", &short);
        assert!(inline.args.iter().any(|a| a.contains("--model")));
        assert!(!std::env::temp_dir()
            .join("kleiber-launch")
            .join(format!("{short_name}.sh"))
            .exists());
    }

    #[test]
    fn panes_get_a_utf8_character_locale_on_a_server_without_one() {
        let Some(seen) = pane_locale("none", &[]) else {
            return;
        };
        assert_eq!(seen, "UTF-8|||en_US.UTF-8|it's set");
    }

    #[test]
    fn panes_drop_a_non_utf8_override() {
        let Some(seen) = pane_locale("posix", &[("LC_ALL", "C")]) else {
            return;
        };
        assert_eq!(seen, "UTF-8|||en_US.UTF-8|it's set");
    }

    #[test]
    fn panes_keep_the_users_utf8_locale() {
        let Some(seen) = pane_locale("lang", &[("LANG", "es_ES.UTF-8")]) else {
            return;
        };
        assert_eq!(seen, "UTF-8|es_ES.UTF-8|||it's set");
        let Some(seen) = pane_locale("all", &[("LC_ALL", "es_ES.UTF-8")]) else {
            return;
        };
        assert_eq!(seen, "UTF-8||es_ES.UTF-8||it's set");
    }

    #[test]
    fn wraps_command_in_detached_tmux_session() {
        let inner = AgentCommandSpec {
            program: "claude".into(),
            args: vec!["--model".into(), "sonnet".into()],
            env: vec![("CLAUDE_CONFIG_DIR".into(), "~/.claude-personal".into())],
            working_dir: "~/Projects/demo".into(),
            command_preview: "claude --model sonnet".into(),
        };
        let (name, wrapped) = wrap_in_tmux_command("sess:1", &inner);
        assert_eq!(name, "kleiber-sess-1");
        assert_eq!(wrapped.program, "tmux");
        assert_eq!(wrapped.args[0], "new-session");
        assert!(wrapped.args.contains(&"120".to_string()));
        assert!(!wrapped.working_dir.starts_with('~'));
        assert!(wrapped.args.contains(&"remain-on-exit".to_string()));
    }

    #[test]
    fn builds_commands_for_iterm_ghostty_warp_and_terminal() {
        let iterm = build_open_terminal_command("kleiber-s1", PreferredTerminal::Iterm);
        assert!(iterm.args[1].contains("tell application \"iTerm\""));
        assert!(iterm.args[1].contains("tmux attach -t kleiber-s1"));

        let ghostty = build_open_terminal_command("kleiber-s1", PreferredTerminal::Ghostty);
        assert_eq!(ghostty.program, "open");
        assert!(ghostty.args.contains(&"Ghostty".to_string()));

        let warp = build_open_terminal_command("kleiber-s1", PreferredTerminal::Warp);
        assert!(warp.args[1].contains("Warp"));

        let term = build_open_terminal_command("kleiber-s1", PreferredTerminal::Terminal);
        assert!(term.args[1].contains("tell application \"Terminal\""));
    }

    #[test]
    fn captures_and_sends_keys_literals_and_special_keys_through_executor() {
        let ok_exec = FakeExec {
            exit_code: 0,
            stdout: "agent output\n".into(),
            stderr: String::new(),
        };
        assert_eq!(
            capture_tmux_pane(&ok_exec, "kleiber-s1").unwrap(),
            "agent output\n"
        );
        assert!(send_tmux_keys(&ok_exec, "kleiber-s1", "continue").is_ok());
        assert!(send_tmux_literal(&ok_exec, "kleiber-s1", "abc#123").is_ok());
        assert!(send_tmux_literal(&ok_exec, "kleiber-s1", "").is_ok());
        assert!(send_tmux_special_key(&ok_exec, "kleiber-s1", "Down").is_ok());
        assert!(send_tmux_special_key(&ok_exec, "kleiber-s1", "InvalidKey").is_err());
        assert!(resize_tmux_window(&ok_exec, "kleiber-s1", 92, 30).is_ok());
        assert!(kill_tmux_session(&ok_exec, "kleiber-s1").is_ok());
        assert!(open_external_url(&ok_exec, "https://github.com/jarcos/kleiber").is_ok());
        assert!(open_external_url(&ok_exec, "file:///etc/passwd").is_err());
        assert!(open_tmux_in_terminal(&ok_exec, "kleiber-s1", PreferredTerminal::Auto).is_ok());
        assert!(TmuxLivenessProbe::with_executor(Arc::new(FakeExec {
            exit_code: 0,
            stdout: String::new(),
            stderr: String::new(),
        }))
        .is_tmux_session_alive("kleiber-s1"));
        assert!(TmuxLivenessProbe::with_executor(Arc::new(FakeExec {
            exit_code: 0,
            stdout: "1\n".into(),
            stderr: String::new(),
        }))
        .is_tmux_pane_dead("kleiber-s1"));
        assert!(!TmuxLivenessProbe::with_executor(Arc::new(FakeExec {
            exit_code: 0,
            stdout: "0\n".into(),
            stderr: String::new(),
        }))
        .is_tmux_pane_dead("kleiber-s1"));
        assert_eq!(
            TmuxLivenessProbe::with_executor(Arc::new(FakeExec {
                exit_code: 0,
                stdout: "pane line\n".into(),
                stderr: String::new(),
            }))
            .capture_tmux_pane("kleiber-s1")
            .unwrap(),
            "pane line\n"
        );

        let err_exec = FakeExec {
            exit_code: 1,
            stdout: String::new(),
            stderr: "session not found".into(),
        };
        assert!(!TmuxLivenessProbe::with_executor(Arc::new(FakeExec {
            exit_code: 1,
            stdout: String::new(),
            stderr: "no such session".into(),
        }))
        .is_tmux_session_alive("kleiber-missing"));
        assert!(capture_tmux_pane(&err_exec, "kleiber-missing").is_err());
        assert!(send_tmux_keys(&err_exec, "kleiber-missing", "hi").is_err());
        assert!(send_tmux_literal(&err_exec, "kleiber-missing", "hi").is_err());
        assert!(send_tmux_special_key(&err_exec, "kleiber-missing", "Enter").is_err());
        assert!(resize_tmux_window(&err_exec, "kleiber-missing", 92, 30).is_err());
        assert!(kill_tmux_session(&err_exec, "kleiber-missing").is_err());
        assert!(open_external_url(&err_exec, "https://example.com").is_err());
        assert!(
            open_tmux_in_terminal(&err_exec, "kleiber-missing", PreferredTerminal::Iterm).is_err()
        );
    }
}
