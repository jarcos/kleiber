use crate::application::ports::ProviderReadinessProbe;
use crate::application::sessions::ProviderRuntimeSettings;
use crate::domain::readiness::ProviderReadiness;
use crate::domain::routing::{ProviderKind, ProviderProfile};

/// Specification for launching an official interactive CLI sign-in flow in a PTY.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInLaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// Checks authentication and CLI readiness across all configured providers.
pub fn check_providers_readiness(
    probe: &dyn ProviderReadinessProbe,
    profiles: &[ProviderProfile],
    runtime_settings: &[ProviderRuntimeSettings],
) -> Vec<ProviderReadiness> {
    profiles
        .iter()
        .map(|profile| {
            let runtime = runtime_settings
                .iter()
                .find(|r| r.provider_id == profile.id);
            probe.check_provider(
                profile,
                runtime.and_then(|r| r.binary.as_deref()),
                runtime.and_then(|r| r.config_dir.as_deref()),
            )
        })
        .collect()
}

/// Builds the official documented CLI sign-in command for a configured provider.
pub fn build_signin_spec(
    profiles: &[ProviderProfile],
    runtime_settings: &[ProviderRuntimeSettings],
    provider_id: &str,
    expanded_config_dir: Option<String>,
) -> Result<SignInLaunchSpec, String> {
    let profile = profiles
        .iter()
        .find(|p| p.id == provider_id)
        .ok_or_else(|| format!("provider '{provider_id}' is not configured"))?;
    let runtime = runtime_settings
        .iter()
        .find(|r| r.provider_id == provider_id);
    let binary_override = runtime
        .and_then(|r| r.binary.as_deref())
        .filter(|s| !s.trim().is_empty());
    let expanded_config_dir = expanded_config_dir.filter(|s| !s.trim().is_empty());

    match profile.kind {
        ProviderKind::ClaudeCli => {
            let mut env = Vec::new();
            if let Some(dir) = expanded_config_dir {
                env.push(("CLAUDE_CONFIG_DIR".to_string(), dir));
            }
            Ok(SignInLaunchSpec {
                program: binary_override.unwrap_or("claude").to_string(),
                args: vec!["auth".to_string(), "login".to_string()],
                env,
            })
        }
        ProviderKind::AgyCli => Ok(SignInLaunchSpec {
            program: binary_override.unwrap_or("agy").to_string(),
            args: vec![],
            env: vec![],
        }),
        ProviderKind::CodexCli => {
            let mut env = Vec::new();
            if let Some(dir) = expanded_config_dir {
                env.push(("CODEX_HOME".to_string(), dir));
            }
            Ok(SignInLaunchSpec {
                program: binary_override.unwrap_or("codex").to_string(),
                args: vec!["login".to_string()],
                env,
            })
        }
        _ => Err(format!(
            "interactive CLI sign-in is not supported for '{}'",
            profile.display_name
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::readiness::ProviderReadinessState;
    use crate::domain::routing::ModelTiers;

    struct StubProbe;
    impl ProviderReadinessProbe for StubProbe {
        fn check_provider(
            &self,
            profile: &ProviderProfile,
            _: Option<&str>,
            _: Option<&str>,
        ) -> ProviderReadiness {
            ProviderReadiness {
                provider_id: profile.id.clone(),
                display_name: profile.display_name.clone(),
                state: ProviderReadinessState::Ready,
                detail: "ok".into(),
                can_sign_in: true,
            }
        }
    }

    #[test]
    fn checks_all_providers_and_builds_official_signin_specs() {
        let mut profiles = ProviderProfile::default_reference_profiles();
        profiles.push(ProviderProfile {
            id: "codex".into(),
            display_name: "Codex".into(),
            kind: ProviderKind::CodexCli,
            enabled: false,
            available_quota_pct: 100,
            models: ModelTiers {
                light: "mini".into(),
                standard: "std".into(),
                deep: "pro".into(),
            },
        });
        profiles.push(ProviderProfile {
            id: "openrouter".into(),
            display_name: "OpenRouter".into(),
            kind: ProviderKind::OpenAiCompatibleApi,
            enabled: false,
            available_quota_pct: 100,
            models: ModelTiers {
                light: "a".into(),
                standard: "b".into(),
                deep: "c".into(),
            },
        });
        let runtimes = vec![ProviderRuntimeSettings {
            provider_id: "claude-personal".into(),
            binary: Some("/usr/local/bin/claude".into()),
            config_dir: Some("~/.claude-work".into()),
        }];

        let results = check_providers_readiness(&StubProbe, &profiles, &runtimes);
        assert_eq!(results.len(), 4);

        let claude = build_signin_spec(
            &profiles,
            &runtimes,
            "claude-personal",
            Some("/tmp/claude-work".into()),
        )
        .unwrap();
        assert_eq!(claude.program, "/usr/local/bin/claude");
        assert_eq!(claude.args, vec!["auth", "login"]);
        assert_eq!(
            claude.env,
            vec![("CLAUDE_CONFIG_DIR".into(), "/tmp/claude-work".into())]
        );

        let agy = build_signin_spec(&profiles, &runtimes, "antigravity", None).unwrap();
        assert_eq!(agy.program, "agy");
        assert!(agy.args.is_empty());

        let codex = build_signin_spec(&profiles, &runtimes, "codex", None).unwrap();
        assert_eq!(codex.program, "codex");
        assert_eq!(codex.args, vec!["login"]);
        assert!(codex.env.is_empty());

        assert!(build_signin_spec(&profiles, &runtimes, "openrouter", None).is_err());
        assert!(build_signin_spec(&profiles, &runtimes, "missing", None).is_err());
    }

    #[test]
    fn codex_signin_uses_expanded_config_dir_as_codex_home_when_configured() {
        let profiles = vec![ProviderProfile {
            id: "codex-work".into(),
            display_name: "Codex Work".into(),
            kind: ProviderKind::CodexCli,
            enabled: true,
            available_quota_pct: 100,
            models: ModelTiers {
                light: "mini".into(),
                standard: "std".into(),
                deep: "pro".into(),
            },
        }];
        let runtimes = vec![ProviderRuntimeSettings {
            provider_id: "codex-work".into(),
            binary: Some("/opt/bin/codex".into()),
            config_dir: Some("~/.codex-work".into()),
        }];

        let with_dir = build_signin_spec(
            &profiles,
            &runtimes,
            "codex-work",
            Some("/tmp/codex-work".into()),
        )
        .unwrap();
        assert_eq!(with_dir.program, "/opt/bin/codex");
        assert_eq!(with_dir.args, vec!["login"]);
        assert_eq!(
            with_dir.env,
            vec![("CODEX_HOME".into(), "/tmp/codex-work".into())]
        );

        let without_dir = build_signin_spec(&profiles, &runtimes, "codex-work", None).unwrap();
        assert!(without_dir.env.is_empty());

        let blank_dir =
            build_signin_spec(&profiles, &runtimes, "codex-work", Some("   ".into())).unwrap();
        assert!(blank_dir.env.is_empty());
    }
}
