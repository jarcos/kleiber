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
            let mut cut = 77;
            while !arg.is_char_boundary(cut) {
                cut -= 1;
            }
            format!("{}...", &arg[..cut])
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
    fn truncates_multibyte_utf8_arguments_on_char_boundaries_without_panicking() {
        let cases: &[(usize, char)] = &[
            // 2-byte 'ñ' straddling byte 77 (bytes 76..78)
            (76, 'ñ'),
            // 3-byte '—' ending at 77 (valid boundary) and straddling byte 77 (75..78, 76..79)
            (74, '—'),
            (75, '—'),
            (76, '—'),
            // 4-byte emoji straddling byte 77 at every continuation byte (74..78, 75..79, 76..80)
            (74, '🚀'),
            (75, '🚀'),
            (76, '🚀'),
        ];

        for &(prefix_len, ch) in cases {
            let arg = format!("{}{}{}", "a".repeat(prefix_len), ch, "z".repeat(20));
            assert!(arg.len() > 80);
            let preview = format_command_preview(&[], "claude", &[arg]);
            if prefix_len + ch.len_utf8() <= 77 {
                assert_eq!(
                    preview,
                    format!("claude '{}{}...'", "a".repeat(prefix_len), ch)
                );
            } else {
                assert_eq!(preview, format!("claude {}...", "a".repeat(prefix_len)));
            }
        }

        let brief = "# Fresh-Context Task Brief — Kleiber: Diseño & UTF-8 seguridad 🚀 con más texto para superar ochenta bytes".to_string();
        assert!(!brief.is_char_boundary(77) || brief.len() > 80);
        let brief_preview = format_command_preview(&[], "claude", &[brief]);
        assert!(brief_preview.starts_with("claude '# Fresh-Context Task Brief — Kleiber:"));
        assert!(brief_preview.ends_with("...'"));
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
