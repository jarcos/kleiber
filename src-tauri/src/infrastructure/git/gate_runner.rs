use std::fs;
use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, GateRunner};
use crate::domain::gate::{GateEvaluation, GatePolicy};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};
use crate::infrastructure::config::expand_user_path;

/// Shell-backed verification gate runner executing `.gate` (or legacy `.puerta`) in a project directory.
pub struct ShellGateRunner {
    executor: Arc<dyn ProcessExecutor>,
}

impl ShellGateRunner {
    pub fn system() -> Self {
        Self {
            executor: Arc::new(SystemProcessExecutor),
        }
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

impl GateRunner for ShellGateRunner {
    fn detect_gate_command(&self, project_path: &str) -> Option<String> {
        let base = expand_user_path(project_path);
        for candidate in [".gate", ".puerta"] {
            let file_path = base.join(candidate);
            if file_path.is_file() {
                let content = fs::read_to_string(&file_path).unwrap_or_default();
                return Some(GatePolicy::command_from_file(candidate, &content));
            }
        }
        None
    }

    fn run_gate(&self, project_path: &str, command: &str) -> Result<GateEvaluation, String> {
        let spec = AgentCommandSpec {
            program: "sh".to_string(),
            args: vec!["-c".to_string(), command.to_string()],
            env: vec![],
            working_dir: project_path.to_string(),
            command_preview: command.to_string(),
        };
        let out = self.executor.execute(&spec)?;
        let combined = if out.stderr.trim().is_empty() {
            out.stdout
        } else if out.stdout.trim().is_empty() {
            out.stderr
        } else {
            format!("{}\n{}", out.stdout, out.stderr)
        };
        Ok(GatePolicy::evaluate(
            Some(command.to_string()),
            Some(out.exit_code),
            &combined,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::GateVerdict;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct StubExecutor(ProcessOutput);
    impl ProcessExecutor for StubExecutor {
        fn execute(&self, _: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn detects_dot_gate_and_legacy_fallback_files() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-gate-detect-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let runner = ShellGateRunner::system();
        let dir_str = dir.to_str().unwrap();

        assert!(runner.detect_gate_command(dir_str).is_none());

        fs::write(dir.join(".puerta"), "sh scripts/check.sh\n").unwrap();
        assert_eq!(
            runner.detect_gate_command(dir_str).as_deref(),
            Some("sh scripts/check.sh")
        );

        fs::write(dir.join(".gate"), "# comment\nsh scripts/gate.sh\n").unwrap();
        assert_eq!(
            runner.detect_gate_command(dir_str).as_deref(),
            Some("sh scripts/gate.sh")
        );

        fs::write(dir.join(".gate"), "#!/usr/bin/env sh\n").unwrap();
        assert_eq!(
            runner.detect_gate_command(dir_str).as_deref(),
            Some("sh .gate")
        );

        // A full gate script runs as a whole, not as its first command.
        fs::write(dir.join(".gate"), "#!/bin/sh\nset -eu\nnpm test\n").unwrap();
        assert_eq!(
            runner.detect_gate_command(dir_str).as_deref(),
            Some("sh .gate")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn evaluates_passing_and_failing_gate_executions() {
        let pass_runner = ShellGateRunner::with_executor(Arc::new(StubExecutor(ProcessOutput {
            exit_code: 0,
            stdout: "All checks green".into(),
            stderr: String::new(),
        })));
        let ok = pass_runner.run_gate(".", "sh .gate").unwrap();
        assert_eq!(ok.verdict, GateVerdict::Passed);
        assert!(ok.tail_output.contains("All checks green"));

        let fail_runner = ShellGateRunner::with_executor(Arc::new(StubExecutor(ProcessOutput {
            exit_code: 1,
            stdout: "step 1 ok".into(),
            stderr: "assertion failed".into(),
        })));
        let fail = fail_runner.run_gate(".", "sh .gate").unwrap();
        assert_eq!(fail.verdict, GateVerdict::Failed);
        assert!(fail.tail_output.contains("assertion failed"));

        let stderr_only = ShellGateRunner::with_executor(Arc::new(StubExecutor(ProcessOutput {
            exit_code: 2,
            stdout: String::new(),
            stderr: "lint error".into(),
        })));
        let fail2 = stderr_only.run_gate(".", "sh .gate").unwrap();
        assert_eq!(fail2.verdict, GateVerdict::Failed);
        assert!(fail2.tail_output.contains("lint error"));
    }
}
