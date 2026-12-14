use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, RepositoryStateReader};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};

/// Reads the uncommitted work of a repository through the `git` CLI.
pub struct GitStateReader {
    executor: Arc<dyn ProcessExecutor>,
}

impl GitStateReader {
    pub fn system() -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor))
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }

    fn git(&self, directory: &str, args: &[&str]) -> Result<String, String> {
        let spec = AgentCommandSpec {
            program: "git".into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            env: vec![],
            working_dir: directory.to_string(),
            command_preview: format!("git {}", args.join(" ")),
        };
        let out = self.executor.execute(&spec)?;
        if out.exit_code != 0 {
            return Err(out.stderr.trim().to_string());
        }
        Ok(out.stdout.trim_end().to_string())
    }
}

impl RepositoryStateReader for GitStateReader {
    fn working_state(&self, directory: &str) -> Result<String, String> {
        let status = self.git(directory, &["status", "--short", "--branch"])?;
        // A repository without commits has no HEAD to diff against.
        let stat = self
            .git(directory, &["diff", "--stat", "HEAD"])
            .unwrap_or_default();
        Ok(format!("{status}\n{stat}").trim_end().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct FakeGit {
        status_exit: i32,
        diff_exit: i32,
    }

    impl ProcessExecutor for FakeGit {
        fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            let (exit_code, stdout) = if spec.args[0] == "status" {
                (self.status_exit, "## main\n M a.rs\n")
            } else {
                (self.diff_exit, " a.rs | 2 +-\n")
            };
            Ok(ProcessOutput {
                exit_code,
                stdout: stdout.into(),
                stderr: "not a git repository".into(),
            })
        }
    }

    fn state(status_exit: i32, diff_exit: i32) -> Result<String, String> {
        GitStateReader::with_executor(Arc::new(FakeGit {
            status_exit,
            diff_exit,
        }))
        .working_state(".")
    }

    #[test]
    fn combines_status_and_diff_stat_and_tolerates_a_missing_head() {
        assert_eq!(state(0, 0).unwrap(), "## main\n M a.rs\n a.rs | 2 +-");
        assert_eq!(state(0, 128).unwrap(), "## main\n M a.rs");
        assert_eq!(state(128, 128).unwrap_err(), "not a git repository");
    }
}
