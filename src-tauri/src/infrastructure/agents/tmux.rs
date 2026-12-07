use crate::application::ports::AgentCommandSpec;
use crate::infrastructure::agents::executor::{shell_quote, ProcessExecutor};
use crate::infrastructure::config::expand_user_path;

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
    let joined = shell_cmd.join(" ");

    let expanded_dir = expand_user_path(&inner.working_dir).display().to_string();
    let args = vec![
        "new-session".to_string(),
        "-d".to_string(),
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

/// Captures the visible terminal buffer of a running Conductor `tmux` session.
pub fn capture_tmux_pane(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
) -> Result<String, String> {
    let spec = AgentCommandSpec {
        program: "tmux".into(),
        args: vec![
            "capture-pane".into(),
            "-p".into(),
            "-t".into(),
            tmux_session.to_string(),
            "-S".into(),
            "-120".into(),
        ],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("tmux capture-pane -p -t {tmux_session}"),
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

/// Sends a line of user input to a running Conductor `tmux` session.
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

/// Opens a native macOS Terminal window attached directly to a running Conductor `tmux` session.
pub fn open_tmux_in_terminal(
    executor: &dyn ProcessExecutor,
    tmux_session: &str,
) -> Result<(), String> {
    let safe = shell_quote(tmux_session);
    let script = format!(
        "tell application \"Terminal\"\nactivate\ndo script \"tmux attach -t {safe}\"\nend tell"
    );
    let spec = AgentCommandSpec {
        program: "osascript".into(),
        args: vec!["-e".into(), script],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("osascript -e 'Terminal: tmux attach -t {safe}'"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "failed to open Terminal for tmux session ({}): {}",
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
        assert!(!wrapped.args[5].starts_with('~'));
        assert!(wrapped.args[6].contains("CLAUDE_CONFIG_DIR="));
        assert!(wrapped.args.contains(&"remain-on-exit".to_string()));
    }

    #[test]
    fn captures_and_sends_keys_through_executor() {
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
        assert!(open_tmux_in_terminal(&ok_exec, "kleiber-s1").is_ok());

        let err_exec = FakeExec {
            exit_code: 1,
            stdout: String::new(),
            stderr: "session not found".into(),
        };
        assert!(capture_tmux_pane(&err_exec, "kleiber-missing").is_err());
        assert!(send_tmux_keys(&err_exec, "kleiber-missing", "hi").is_err());
        assert!(open_tmux_in_terminal(&err_exec, "kleiber-missing").is_err());
    }
}
