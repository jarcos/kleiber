use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::quota::QuotaBalancer;

/// Adapter family for any coding agent CLI, API, or ACP-compatible provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    ClaudeCli,
    AgyCli,
    CodexCli,
    OpenAiCompatibleApi,
    Acp,
    CustomCli,
}

/// Estimated complexity tier for a Kanban task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskComplexity {
    Light,
    Standard,
    Deep,
}

/// Reasoning effort requested from the selected model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelEffort {
    Low,
    Medium,
    High,
}

/// Model mapping per complexity tier for any registered provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelTiers {
    pub light: String,
    pub standard: String,
    pub deep: String,
}

/// Provider-agnostic profile participating in quota-balanced routing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderProfile {
    pub id: String,
    pub display_name: String,
    pub kind: ProviderKind,
    pub enabled: bool,
    pub available_quota_pct: u8,
    pub models: ModelTiers,
}

impl ProviderProfile {
    pub fn model_for(&self, complexity: TaskComplexity) -> (&str, ModelEffort, &'static str) {
        match complexity {
            TaskComplexity::Light => (
                &self.models.light,
                ModelEffort::Low,
                "Light task: fast low-effort model to preserve subscription quota.",
            ),
            TaskComplexity::Standard => (
                &self.models.standard,
                ModelEffort::Medium,
                "Standard task: balanced accuracy and token cost.",
            ),
            TaskComplexity::Deep => (
                &self.models.deep,
                ModelEffort::High,
                "Deep task: high-reasoning model for architecture or critical domain work.",
            ),
        }
    }

    /// Reference defaults shipped out of the box (extensible with Codex, OpenRouter, ACP, etc.).
    pub fn default_reference_profiles() -> Vec<Self> {
        vec![
            Self {
                id: "antigravity".to_string(),
                display_name: "Antigravity (Google AI Pro)".to_string(),
                kind: ProviderKind::AgyCli,
                enabled: true,
                available_quota_pct: 100,
                models: ModelTiers {
                    light: "gemini-4-hydrogen-low".to_string(),
                    standard: "gemini-4-carbon-medium".to_string(),
                    deep: "gemini-4-neon-high".to_string(),
                },
            },
            Self {
                id: "claude-personal".to_string(),
                display_name: "Claude Code (Claude Pro)".to_string(),
                kind: ProviderKind::ClaudeCli,
                enabled: true,
                available_quota_pct: 100,
                models: ModelTiers {
                    light: "sonnet".to_string(),
                    standard: "sonnet".to_string(),
                    deep: "opus".to_string(),
                },
            },
        ]
    }
}

/// Concrete routing recommendation returned for a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRecommendation {
    pub provider_id: String,
    pub provider_name: String,
    pub provider_kind: ProviderKind,
    pub model: String,
    pub effort: ModelEffort,
    pub reason: String,
}

/// Errors returned when routing cannot select an eligible provider.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RoutingError {
    #[error("no enabled provider has remaining quota available")]
    NoQuotaAvailable,
}

/// Provider-agnostic domain service that balances load across any enabled providers
/// while matching task complexity to the right model tier.
pub struct RoutingPolicy;

impl RoutingPolicy {
    pub fn recommend(
        complexity: TaskComplexity,
        providers: &[ProviderProfile],
    ) -> Result<ModelRecommendation, RoutingError> {
        // A provider whose remaining quota cannot cover the task's estimated cost would stop
        // halfway (e.g. 1% of a weekly window left), so it is skipped.
        let needed = QuotaBalancer::estimated_weekly_cost_pct(complexity).max(1);
        let selected = providers
            .iter()
            .filter(|p| p.enabled && p.available_quota_pct >= needed)
            .max_by_key(|p| p.available_quota_pct)
            .ok_or(RoutingError::NoQuotaAvailable)?;

        Ok(Self::pin(complexity, selected))
    }

    /// Routes to `selected` whatever its remaining quota, e.g. to reopen its own conversation.
    pub fn pin(complexity: TaskComplexity, selected: &ProviderProfile) -> ModelRecommendation {
        let (model, effort, reason) = selected.model_for(complexity);

        ModelRecommendation {
            provider_id: selected.id.clone(),
            provider_name: selected.display_name.clone(),
            provider_kind: selected.kind.clone(),
            model: model.to_string(),
            effort,
            reason: reason.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_a_provider_regardless_of_its_remaining_quota() {
        let mut profile = ProviderProfile::default_reference_profiles().remove(1);
        profile.available_quota_pct = 0;
        let pinned = RoutingPolicy::pin(TaskComplexity::Deep, &profile);
        assert_eq!(pinned.provider_id, "claude-personal");
        assert_eq!(pinned.model, "opus");
    }

    #[test]
    fn skips_providers_whose_remaining_quota_cannot_cover_the_task() {
        let mut profiles = ProviderProfile::default_reference_profiles();
        profiles[0].available_quota_pct = 1;
        profiles[1].available_quota_pct = 0;
        assert_eq!(
            RoutingPolicy::recommend(TaskComplexity::Standard, &profiles),
            Err(RoutingError::NoQuotaAvailable)
        );
        let light = RoutingPolicy::recommend(TaskComplexity::Light, &profiles).unwrap();
        assert_eq!(light.provider_id, profiles[0].id);

        profiles[1].available_quota_pct = 5;
        let deep_pick = RoutingPolicy::recommend(TaskComplexity::Deep, &profiles);
        assert_eq!(deep_pick, Err(RoutingError::NoQuotaAvailable));
        let standard = RoutingPolicy::recommend(TaskComplexity::Standard, &profiles).unwrap();
        assert_eq!(standard.provider_id, profiles[1].id);
    }

    #[test]
    fn fails_when_no_enabled_provider_has_quota() {
        let mut profiles = ProviderProfile::default_reference_profiles();
        for profile in &mut profiles {
            profile.available_quota_pct = 0;
        }
        assert_eq!(
            RoutingPolicy::recommend(TaskComplexity::Light, &profiles),
            Err(RoutingError::NoQuotaAvailable)
        );
    }

    #[test]
    fn balances_across_any_registered_providers_including_codex_and_openrouter() {
        let providers = vec![
            ProviderProfile {
                id: "claude".into(),
                display_name: "Claude Code".into(),
                kind: ProviderKind::ClaudeCli,
                enabled: true,
                available_quota_pct: 40,
                models: ModelTiers {
                    light: "sonnet".into(),
                    standard: "sonnet".into(),
                    deep: "opus".into(),
                },
            },
            ProviderProfile {
                id: "openrouter".into(),
                display_name: "OpenRouter".into(),
                kind: ProviderKind::OpenAiCompatibleApi,
                enabled: true,
                available_quota_pct: 95,
                models: ModelTiers {
                    light: "google/gemini-2.5-flash".into(),
                    standard: "anthropic/claude-sonnet-4".into(),
                    deep: "anthropic/claude-opus-4".into(),
                },
            },
            ProviderProfile {
                id: "codex".into(),
                display_name: "Codex CLI".into(),
                kind: ProviderKind::CodexCli,
                enabled: false,
                available_quota_pct: 100,
                models: ModelTiers {
                    light: "gpt-5-mini".into(),
                    standard: "gpt-5".into(),
                    deep: "gpt-5-pro".into(),
                },
            },
        ];

        let light = RoutingPolicy::recommend(TaskComplexity::Light, &providers).unwrap();
        assert_eq!(light.provider_id, "openrouter");
        assert_eq!(light.provider_kind, ProviderKind::OpenAiCompatibleApi);
        assert_eq!(light.model, "google/gemini-2.5-flash");
        assert_eq!(light.effort, ModelEffort::Low);

        let standard = RoutingPolicy::recommend(TaskComplexity::Standard, &providers).unwrap();
        assert_eq!(standard.model, "anthropic/claude-sonnet-4");
        assert_eq!(standard.effort, ModelEffort::Medium);

        let deep = RoutingPolicy::recommend(TaskComplexity::Deep, &providers).unwrap();
        assert_eq!(deep.model, "anthropic/claude-opus-4");
        assert_eq!(deep.effort, ModelEffort::High);
    }
}
