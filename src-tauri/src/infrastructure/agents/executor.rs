use std::process::Command;

use crate::application::ports::AgentCommandSpec;
use crate::infrastructure::config::expand_user_path;

/// Raw output of a subprocess execution (abstracted for deterministic unit tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Narrow OS process executor seam inside infrastructure.
pub trait ProcessExecutor: Send + Sync {
    fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String>;
}

/// Real OS process executor backed by `std::process::Command`.
pub struct SystemProcessExecutor;

impl ProcessExecutor for SystemProcessExecutor {
    fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args);
        cmd.current_dir(expand_user_path(&spec.working_dir));
        for (key, value) in &spec.env {
            cmd.env(key, value);
        }
        let output = cmd
            .output()
            .map_err(|e| format!("failed to run '{}': {e}", spec.program))?;
        Ok(ProcessOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }
}

/// Formats a shell-safe preview string for UI inspection and tmux launches.
pub fn shell_quote(value: &str) -> String {
    if value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/' | '.' | ':' | '~' | '='))
        && !value.is_empty()
    {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

pub fn format_command_preview(env: &[(String, String)], program: &str, args: &[String]) -> String {
    let mut parts = Vec::new();
    for (k, v) in env {
        parts.push(format!("{k}={}", shell_quote(v)));
    }
    parts.push(shell_quote(program));
    for arg in args {
        let shortened = if arg.len() > 80 {
            format!("{}...", &arg[..77])
        } else {
            arg.clone()
        };
        parts.push(shell_quote(&shortened));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_arguments_safely_and_formats_readable_preview() {
        assert_eq!(shell_quote("sonnet"), "sonnet");
        assert_eq!(shell_quote("hello 'world'"), "'hello '\\''world'\\'''");

        let preview = format_command_preview(
            &[("CLAUDE_CONFIG_DIR".into(), "~/.claude-personal".into())],
            "claude",
            &["--model".into(), "opus".into(), "x".repeat(120)],
        );
        assert!(preview.contains("CLAUDE_CONFIG_DIR=~/.claude-personal"));
        assert!(preview.contains("claude --model opus"));
        assert!(preview.contains("..."));
    }

    #[test]
    fn system_executor_runs_real_echo_command() {
        let exec = SystemProcessExecutor;
        let out = exec
            .execute(&AgentCommandSpec {
                program: "sh".into(),
                args: vec!["-c".into(), "echo $KLEIBER_OK".into()],
                env: vec![("KLEIBER_OK".into(), "ready".into())],
                working_dir: std::env::temp_dir().to_string_lossy().to_string(),
                command_preview: "sh -c echo".into(),
            })
            .unwrap();
        assert_eq!(out.exit_code, 0);
        assert_eq!(out.stdout.trim(), "ready");
    }
}
