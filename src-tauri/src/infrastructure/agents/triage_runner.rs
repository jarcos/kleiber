use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, TriageRunner};
use crate::domain::routing::{ModelRecommendation, ProviderKind};
use crate::infrastructure::agents::codex_cli::codex_mcp_override;
use crate::infrastructure::agents::executor::{
    format_command_preview, ProcessExecutor, SystemProcessExecutor,
};
use crate::infrastructure::config::expand_user_path;

/// Runs a single fast, zero-MCP task-scoping prompt through the selected provider CLI.
pub struct CliTriageRunner {
    executor: Arc<dyn ProcessExecutor>,
    temp_dir: PathBuf,
}

impl CliTriageRunner {
    pub fn system(temp_dir: PathBuf) -> Self {
        Self {
            executor: Arc::new(SystemProcessExecutor),
            temp_dir,
        }
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>, temp_dir: PathBuf) -> Self {
        Self { executor, temp_dir }
    }

    fn write_empty_mcp_config(&self) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.temp_dir)
            .map_err(|e| format!("failed to prepare ephemeral mcp dir: {e}"))?;
        let path = self.temp_dir.join("mcp-triage-empty.json");
        fs::write(&path, r#"{"mcpServers":{}}"#)
            .map_err(|e| format!("failed to write ephemeral mcp config: {e}"))?;
        Ok(path)
    }

    fn build_spec(
        &self,
        working_dir: &str,
        recommendation: &ModelRecommendation,
        binary: Option<&str>,
        config_dir: Option<&str>,
        prompt: &str,
    ) -> Result<AgentCommandSpec, String> {
        match recommendation.provider_kind {
            ProviderKind::ClaudeCli => {
                let program = binary.unwrap_or("claude").to_string();
                let mut env = Vec::new();
                if let Some(dir) = config_dir {
                    env.push((
                        "CLAUDE_CONFIG_DIR".to_string(),
                        expand_user_path(dir).display().to_string(),
                    ));
                }
                let mcp_path = self.write_empty_mcp_config()?;
                let args = vec![
                    "--model".to_string(),
                    recommendation.model.clone(),
                    "--effort".to_string(),
                    "low".to_string(),
                    "--strict-mcp-config".to_string(),
                    "--mcp-config".to_string(),
                    mcp_path.display().to_string(),
                    "-p".to_string(),
                    prompt.to_string(),
                ];
                let command_preview = format_command_preview(&env, &program, &args);
                Ok(AgentCommandSpec {
                    program,
                    args,
                    env,
                    working_dir: working_dir.to_string(),
                    command_preview,
                })
            }
            ProviderKind::AgyCli => {
                let program = binary.unwrap_or("agy").to_string();
                let args = vec![
                    "--model".to_string(),
                    recommendation.model.clone(),
                    "-p".to_string(),
                    prompt.to_string(),
                ];
                let command_preview = format_command_preview(&[], &program, &args);
                Ok(AgentCommandSpec {
                    program,
                    args,
                    env: vec![],
                    working_dir: working_dir.to_string(),
                    command_preview,
                })
            }
            ProviderKind::CodexCli => {
                let program = binary.unwrap_or("codex").to_string();
                let mut env = Vec::new();
                if let Some(dir) = config_dir {
                    env.push((
                        "CODEX_HOME".to_string(),
                        expand_user_path(dir).display().to_string(),
                    ));
                }
                // Scoping only reads: read-only sandbox, no MCPs, nothing saved to resume.
                let mut args = vec![
                    "exec".to_string(),
                    "--sandbox".to_string(),
                    "read-only".to_string(),
                    "--skip-git-repo-check".to_string(),
                    "--ephemeral".to_string(),
                    "-m".to_string(),
                    recommendation.model.clone(),
                    "-c".to_string(),
                    "model_reasoning_effort=\"low\"".to_string(),
                ];
                if let Some(servers) = codex_mcp_override(config_dir, working_dir, &[], &[]) {
                    args.push("-c".to_string());
                    args.push(format!("mcp_servers={servers}"));
                }
                args.push("--".to_string());
                args.push(prompt.to_string());
                let command_preview = format_command_preview(&env, &program, &args);
                Ok(AgentCommandSpec {
                    program,
                    args,
                    env,
                    working_dir: working_dir.to_string(),
                    command_preview,
                })
            }
            _ => Err(format!(
                "provider kind '{:?}' does not yet have a CLI triage runner",
                recommendation.provider_kind
            )),
        }
    }
}

impl TriageRunner for CliTriageRunner {
    fn supports(&self, kind: &ProviderKind) -> bool {
        matches!(
            kind,
            ProviderKind::ClaudeCli | ProviderKind::AgyCli | ProviderKind::CodexCli
        )
    }

    fn run_scoping_prompt(
        &self,
        working_dir: &str,
        recommendation: &ModelRecommendation,
        binary: Option<&str>,
        config_dir: Option<&str>,
        prompt: &str,
    ) -> Result<String, String> {
        let spec = self.build_spec(working_dir, recommendation, binary, config_dir, prompt)?;
        let out = self.executor.execute(&spec)?;
        if out.exit_code != 0 && out.stdout.trim().is_empty() {
            return Err(format!(
                "triage agent exited with code {}: {}",
                out.exit_code,
                out.stderr.trim()
            ));
        }
        Ok(out.stdout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::routing::ModelEffort;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct StubExec(ProcessOutput);
    impl ProcessExecutor for StubExec {
        fn execute(&self, _: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn runs_scoping_prompts_for_claude_and_agy_and_handles_errors() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-triage-runner-test-{}", std::process::id()));
        let ok_runner = CliTriageRunner::with_executor(
            Arc::new(StubExec(ProcessOutput {
                exit_code: 0,
                stdout: r#"{"title":"Signed DMG"}"#.into(),
                stderr: String::new(),
            })),
            dir.clone(),
        );

        let claude_rec = ModelRecommendation {
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: ModelEffort::Low,
            reason: "Light".into(),
        };
        let out = ok_runner
            .run_scoping_prompt(
                ".",
                &claude_rec,
                Some("claude"),
                Some("~/.claude-personal"),
                "Scope release",
            )
            .unwrap();
        assert!(out.contains("Signed DMG"));

        let agy_rec = ModelRecommendation {
            provider_id: "antigravity".into(),
            provider_name: "Antigravity".into(),
            provider_kind: ProviderKind::AgyCli,
            model: "gemini-4-hydrogen-low".into(),
            effort: ModelEffort::Low,
            reason: "Light".into(),
        };
        assert!(ok_runner
            .run_scoping_prompt(".", &agy_rec, Some("agy"), None, "Scope")
            .is_ok());

        assert!(ok_runner.supports(&ProviderKind::ClaudeCli));
        assert!(ok_runner.supports(&ProviderKind::AgyCli));
        assert!(ok_runner.supports(&ProviderKind::CodexCli));
        assert!(!ok_runner.supports(&ProviderKind::Acp));

        let codex_rec = ModelRecommendation {
            provider_id: "codex".into(),
            provider_name: "Codex CLI".into(),
            provider_kind: ProviderKind::CodexCli,
            model: "gpt-test".into(),
            effort: ModelEffort::Low,
            reason: "Light".into(),
        };
        let spec = ok_runner
            .build_spec(".", &codex_rec, None, Some("/tmp/codex-home"), "Scope")
            .unwrap();
        assert_eq!(spec.program, "codex");
        assert_eq!(&spec.args[..3], ["exec", "--sandbox", "read-only"]);
        assert_eq!(spec.args.last().map(String::as_str), Some("Scope"));
        assert_eq!(spec.env[0].0, "CODEX_HOME");
        assert!(ok_runner
            .run_scoping_prompt(".", &codex_rec, Some("codex"), None, "Scope")
            .unwrap()
            .contains("Signed DMG"));

        let unsupported = ModelRecommendation {
            provider_kind: ProviderKind::Acp,
            ..agy_rec.clone()
        };
        assert!(ok_runner
            .run_scoping_prompt(".", &unsupported, None, None, "Scope")
            .is_err());

        let fail_runner = CliTriageRunner::with_executor(
            Arc::new(StubExec(ProcessOutput {
                exit_code: 1,
                stdout: String::new(),
                stderr: "auth expired".into(),
            })),
            dir.clone(),
        );
        assert!(fail_runner
            .run_scoping_prompt(".", &agy_rec, None, None, "Scope")
            .is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
