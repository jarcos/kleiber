use serde::{Deserialize, Serialize};

use crate::domain::routing::{
    ModelRecommendation, ProviderProfile, RoutingError, RoutingPolicy, TaskComplexity,
};

/// Operational health summary exposed by Kleiber's core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthSummary {
    pub app_name: String,
    pub version: String,
    pub configured_providers: Vec<ProviderProfile>,
    pub open_source_mode: bool,
}

pub fn get_health_summary(providers: Vec<ProviderProfile>) -> HealthSummary {
    HealthSummary {
        app_name: "Kleiber".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        configured_providers: providers,
        open_source_mode: true,
    }
}

pub fn recommend_model_for_task(
    complexity: TaskComplexity,
    providers: &[ProviderProfile],
) -> Result<ModelRecommendation, RoutingError> {
    RoutingPolicy::recommend(complexity, providers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_health_summary_with_configured_providers() {
        let profiles = ProviderProfile::default_reference_profiles();
        let summary = get_health_summary(profiles.clone());
        assert_eq!(summary.app_name, "Kleiber");
        assert!(summary.open_source_mode);
        assert_eq!(summary.configured_providers.len(), profiles.len());
    }

    #[test]
    fn delegates_routing_recommendation_to_domain_policy() {
        let mut profiles = ProviderProfile::default_reference_profiles();
        profiles[0].available_quota_pct = 80;
        profiles[1].available_quota_pct = 95;
        let rec = recommend_model_for_task(TaskComplexity::Deep, &profiles).unwrap();
        assert_eq!(rec.provider_id, "claude-personal");
        assert_eq!(rec.model, "opus");
    }
}
