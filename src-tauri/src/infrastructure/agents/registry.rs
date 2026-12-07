use std::path::PathBuf;

use crate::application::ports::{AgentRunner, RunnerResolver};
use crate::domain::routing::ProviderKind;
use crate::infrastructure::agents::agy_cli::AgyCliAdapter;
use crate::infrastructure::agents::claude_cli::ClaudeCliAdapter;

/// Extensible provider registry wiring concrete adapters behind `RunnerResolver`.
/// Ships Claude Code and Antigravity as reference adapters; additional adapters
/// (Codex, OpenRouter, OpenCode, ACP) plug in here without touching domain/application.
pub struct AgentRunnerRegistry {
    runners: Vec<Box<dyn AgentRunner>>,
}

impl AgentRunnerRegistry {
    pub fn with_reference_adapters(temp_mcp_dir: PathBuf) -> Self {
        Self {
            runners: vec![
                Box::new(ClaudeCliAdapter::new(temp_mcp_dir)),
                Box::new(AgyCliAdapter::new()),
            ],
        }
    }
}

impl RunnerResolver for AgentRunnerRegistry {
    fn resolve(&self, kind: &ProviderKind) -> Result<&dyn AgentRunner, String> {
        self.runners
            .iter()
            .find(|r| &r.provider_kind() == kind)
            .map(|r| r.as_ref())
            .ok_or_else(|| {
                format!(
                    "no runner adapter registered yet for provider kind '{kind:?}' (plug one into AgentRunnerRegistry)"
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_reference_adapters_and_reports_unregistered_kinds_cleanly() {
        let registry = AgentRunnerRegistry::with_reference_adapters(std::env::temp_dir());
        assert_eq!(
            registry
                .resolve(&ProviderKind::ClaudeCli)
                .unwrap()
                .provider_kind(),
            ProviderKind::ClaudeCli
        );
        assert_eq!(
            registry
                .resolve(&ProviderKind::AgyCli)
                .unwrap()
                .provider_kind(),
            ProviderKind::AgyCli
        );
        assert!(registry.resolve(&ProviderKind::CodexCli).is_err());
        assert!(registry.resolve(&ProviderKind::Acp).is_err());
    }
}
