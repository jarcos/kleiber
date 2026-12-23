use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use crate::application::ports::{AgentRunner, RunnerResolver};
use crate::domain::routing::ProviderKind;
use crate::infrastructure::agents::agy_cli::AgyCliAdapter;
use crate::infrastructure::agents::claude_cli::ClaudeCliAdapter;
use crate::infrastructure::agents::codex_cli::CodexCliAdapter;
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};
use crate::infrastructure::agents::mcp_stdio::prune_ephemeral_mcp_configs;

/// Extensible provider registry wiring concrete adapters behind `RunnerResolver`.
/// Ships Claude Code, Antigravity and Codex CLI adapters; additional adapters
/// (OpenRouter, OpenCode, ACP) plug in here without touching domain/application.
pub struct AgentRunnerRegistry {
    runners: Vec<Box<dyn AgentRunner>>,
    temp_mcp_dir: PathBuf,
}

impl AgentRunnerRegistry {
    pub fn with_reference_adapters(temp_mcp_dir: PathBuf) -> Self {
        Self::with_executor(temp_mcp_dir, Arc::new(SystemProcessExecutor))
    }

    /// Wires the reference adapters on a shared executor (e.g. a killable, tracked one).
    pub fn with_executor(temp_mcp_dir: PathBuf, executor: Arc<dyn ProcessExecutor>) -> Self {
        Self {
            runners: vec![
                Box::new(ClaudeCliAdapter::with_executor(
                    executor.clone(),
                    temp_mcp_dir.clone(),
                )),
                Box::new(AgyCliAdapter::with_executor(executor.clone())),
                Box::new(CodexCliAdapter::with_executor(executor)),
            ],
            temp_mcp_dir,
        }
    }
}

impl RunnerResolver for AgentRunnerRegistry {
    fn prune_finished_sessions(&self, live_session_ids: &HashSet<String>) {
        prune_ephemeral_mcp_configs(&self.temp_mcp_dir, live_session_ids);
    }

    fn resolve(&self, kind: &ProviderKind) -> Result<&dyn AgentRunner, String> {
        self.runners
            .iter()
            .find(|r| &r.provider_kind() == kind)
            .map(|r| r.as_ref())
            .ok_or_else(|| {
                format!(
                    "No launch adapter is registered for provider kind '{kind:?}' in this version of Kleiber. Use a Claude Code, Antigravity or Codex CLI provider instead."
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
        assert_eq!(
            registry
                .resolve(&ProviderKind::CodexCli)
                .unwrap()
                .provider_kind(),
            ProviderKind::CodexCli
        );
        let err = registry.resolve(&ProviderKind::Acp).err().unwrap();
        assert!(err.contains("Acp") && err.contains("Codex CLI"), "{err}");
        assert!(registry.supports(&ProviderKind::CodexCli));
        assert!(!registry.supports(&ProviderKind::CustomCli));
        assert!(registry.supports(&ProviderKind::ClaudeCli));
        assert!(registry.resolve(&ProviderKind::Acp).is_err());
    }
}
