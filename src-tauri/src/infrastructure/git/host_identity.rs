use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, GitHostIdentity};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};

/// Reads the signed-in GitHub login through the `gh` CLI. Any failure (missing CLI,
/// signed out, offline) yields no owners, so remote repositories are treated as external.
pub struct GhCliIdentity {
    executor: Arc<dyn ProcessExecutor>,
}

impl GhCliIdentity {
    pub fn system() -> Self {
        Self {
            executor: Arc::new(SystemProcessExecutor),
        }
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

impl GitHostIdentity for GhCliIdentity {
    fn own_owners(&self) -> Vec<String> {
        let output = self.executor.execute(&AgentCommandSpec {
            program: "gh".to_string(),
            args: vec![
                "api".to_string(),
                "user".to_string(),
                "--jq".to_string(),
                ".login".to_string(),
            ],
            env: vec![("GH_PROMPT_DISABLED".to_string(), "1".to_string())],
            working_dir: std::env::temp_dir().display().to_string(),
            command_preview: "gh api user --jq .login".to_string(),
        });
        match output {
            Ok(out) if out.exit_code == 0 => {
                let login = out.stdout.trim();
                if login.is_empty() {
                    vec![]
                } else {
                    vec![login.to_string()]
                }
            }
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct StubExecutor {
        response: Result<ProcessOutput, String>,
        specs: Mutex<Vec<AgentCommandSpec>>,
    }

    impl StubExecutor {
        fn new(response: Result<ProcessOutput, String>) -> Arc<Self> {
            Arc::new(Self {
                response,
                specs: Mutex::new(vec![]),
            })
        }
    }

    impl ProcessExecutor for StubExecutor {
        fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            self.specs.lock().unwrap().push(spec.clone());
            self.response.clone()
        }
    }

    fn output(exit_code: i32, stdout: &str) -> Result<ProcessOutput, String> {
        Ok(ProcessOutput {
            exit_code,
            stdout: stdout.into(),
            stderr: String::new(),
        })
    }

    #[test]
    fn reads_the_signed_in_login_without_prompting() {
        let exec = StubExecutor::new(output(0, "octocat\n"));
        let identity = GhCliIdentity::with_executor(exec.clone());
        assert_eq!(identity.own_owners(), vec!["octocat".to_string()]);
        let specs = exec.specs.lock().unwrap();
        assert_eq!(specs[0].program, "gh");
        assert_eq!(specs[0].args, vec!["api", "user", "--jq", ".login"]);
        assert!(specs[0]
            .env
            .iter()
            .any(|(k, v)| k == "GH_PROMPT_DISABLED" && v == "1"));
    }

    #[test]
    fn yields_no_owners_when_gh_is_missing_signed_out_or_silent() {
        for response in [
            output(1, ""),
            output(0, "  \n"),
            Err("gh: command not found".to_string()),
        ] {
            let identity = GhCliIdentity::with_executor(StubExecutor::new(response));
            assert!(identity.own_owners().is_empty());
        }
        let _ = GhCliIdentity::system();
    }
}
