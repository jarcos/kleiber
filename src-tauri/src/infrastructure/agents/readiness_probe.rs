use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, ProviderReadinessProbe};
use crate::domain::readiness::{
    classify_missing_cli, parse_agy_readiness, parse_claude_auth_status,
    supports_interactive_signin, ProviderReadiness, ProviderReadinessState,
};
use crate::domain::routing::{ProviderKind, ProviderProfile};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};
use crate::infrastructure::config::expand_user_path;

/// Infrastructure adapter running documented CLI status checks behind `ProviderReadinessProbe`.
pub struct CliReadinessProbe {
    executor: Arc<dyn ProcessExecutor>,
}

impl CliReadinessProbe {
    pub fn system() -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor))
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

impl ProviderReadinessProbe for CliReadinessProbe {
    fn check_provider(
        &self,
        profile: &ProviderProfile,
        binary: Option<&str>,
        config_dir: Option<&str>,
    ) -> ProviderReadiness {
        let can_sign_in = supports_interactive_signin(&profile.kind);
        let (state, detail) = match profile.kind {
            ProviderKind::ClaudeCli => {
                let program = binary.unwrap_or("claude").to_string();
                let mut env = Vec::new();
                if let Some(dir) = config_dir.filter(|s| !s.trim().is_empty()) {
                    env.push((
                        "CLAUDE_CONFIG_DIR".to_string(),
                        expand_user_path(dir).display().to_string(),
                    ));
                }
                let spec = AgentCommandSpec {
                    program: program.clone(),
                    args: vec!["auth".to_string(), "status".to_string()],
                    env,
                    working_dir: ".".to_string(),
                    command_preview: format!("{program} auth status"),
                };
                match self.executor.execute(&spec) {
                    Ok(out) => parse_claude_auth_status(out.exit_code, &out.stdout, &out.stderr),
                    Err(_) => classify_missing_cli(&program),
                }
            }
            ProviderKind::AgyCli => {
                let program = binary.unwrap_or("agy").to_string();
                let spec = AgentCommandSpec {
                    program: program.clone(),
                    args: vec!["usage".to_string(), "--json".to_string()],
                    env: vec![],
                    working_dir: ".".to_string(),
                    command_preview: format!("{program} usage --json"),
                };
                match self.executor.execute(&spec) {
                    Ok(out) => parse_agy_readiness(out.exit_code, &out.stdout, &out.stderr),
                    Err(_) => classify_missing_cli(&program),
                }
            }
            ProviderKind::CodexCli | ProviderKind::Acp | ProviderKind::CustomCli => {
                let default_bin = match profile.kind {
                    ProviderKind::CodexCli => "codex",
                    ProviderKind::Acp => "opencode",
                    _ => "agent",
                };
                let program = binary.unwrap_or(default_bin).to_string();
                let spec = AgentCommandSpec {
                    program: program.clone(),
                    args: vec!["--version".to_string()],
                    env: vec![],
                    working_dir: ".".to_string(),
                    command_preview: format!("{program} --version"),
                };
                match self.executor.execute(&spec) {
                    Ok(out) if out.exit_code == 0 => (
                        ProviderReadinessState::Ready,
                        format!("CLI '{program}' found"),
                    ),
                    Ok(_) => (
                        ProviderReadinessState::SignInRequired,
                        format!("CLI '{program}' needs setup"),
                    ),
                    Err(_) => classify_missing_cli(&program),
                }
            }
            ProviderKind::OpenAiCompatibleApi => (
                ProviderReadinessState::Ready,
                "API endpoint configured".to_string(),
            ),
        };

        ProviderReadiness {
            provider_id: profile.id.clone(),
            display_name: profile.display_name.clone(),
            state,
            detail,
            can_sign_in,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::routing::ModelTiers;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct StubExec(Result<ProcessOutput, String>);
    impl ProcessExecutor for StubExec {
        fn execute(&self, _: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            self.0.clone()
        }
    }

    #[test]
    fn probes_claude_agy_codex_api_and_missing_binaries() {
        let profiles = ProviderProfile::default_reference_profiles();

        let ok_claude = CliReadinessProbe::with_executor(Arc::new(StubExec(Ok(ProcessOutput {
            exit_code: 0,
            stdout: r#"{"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro"}"#.into(),
            stderr: String::new(),
        }))));
        let claude_res = ok_claude.check_provider(&profiles[1], Some("claude"), Some("~/.claude"));
        assert_eq!(claude_res.state, ProviderReadinessState::Ready);
        assert!(claude_res.can_sign_in);

        let ok_agy = CliReadinessProbe::with_executor(Arc::new(StubExec(Ok(ProcessOutput {
            exit_code: 0,
            stdout: r#"{"status":"SUCCESS"}"#.into(),
            stderr: String::new(),
        }))));
        assert_eq!(
            ok_agy.check_provider(&profiles[0], Some("agy"), None).state,
            ProviderReadinessState::Ready
        );

        let missing = CliReadinessProbe::with_executor(Arc::new(StubExec(Err("not found".into()))));
        assert_eq!(
            missing.check_provider(&profiles[1], None, None).state,
            ProviderReadinessState::CliNotFound
        );
        assert_eq!(
            missing.check_provider(&profiles[0], None, None).state,
            ProviderReadinessState::CliNotFound
        );

        let codex = ProviderProfile {
            id: "codex".into(),
            display_name: "Codex".into(),
            kind: ProviderKind::CodexCli,
            enabled: true,
            available_quota_pct: 100,
            models: ModelTiers {
                light: "a".into(),
                standard: "b".into(),
                deep: "c".into(),
            },
        };
        assert_eq!(
            ok_agy.check_provider(&codex, None, None).state,
            ProviderReadinessState::Ready
        );
        assert_eq!(
            missing.check_provider(&codex, None, None).state,
            ProviderReadinessState::CliNotFound
        );

        let api = ProviderProfile {
            kind: ProviderKind::OpenAiCompatibleApi,
            ..codex
        };
        let api_res = missing.check_provider(&api, None, None);
        assert_eq!(api_res.state, ProviderReadinessState::Ready);
        assert!(!api_res.can_sign_in);
    }
}
