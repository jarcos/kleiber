use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::domain::routing::{ProviderProfile, TaskComplexity};

/// Tracked remaining quota and session counters for a registered provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaState {
    pub provider_id: String,
    pub available_pct: u8,
    pub sessions_launched: u32,
    pub rate_limit_hits: u32,
    pub last_updated_unix: u64,
}

/// Pure domain service managing quota accounting across any number of providers.
pub struct QuotaBalancer;

impl QuotaBalancer {
    pub fn estimated_cost_pct(complexity: TaskComplexity) -> u8 {
        match complexity {
            TaskComplexity::Light => 3,
            TaskComplexity::Standard => 8,
            TaskComplexity::Deep => 15,
        }
    }

    pub fn initial_for(profile: &ProviderProfile, now_unix: u64) -> QuotaState {
        QuotaState {
            provider_id: profile.id.clone(),
            available_pct: profile.available_quota_pct.min(100),
            sessions_launched: 0,
            rate_limit_hits: 0,
            last_updated_unix: now_unix,
        }
    }

    pub fn record_launch(
        state: &QuotaState,
        complexity: TaskComplexity,
        rate_limited: bool,
        now_unix: u64,
    ) -> QuotaState {
        let mut next = state.clone();
        next.sessions_launched = next.sessions_launched.saturating_add(1);
        next.last_updated_unix = now_unix;
        if rate_limited {
            next.available_pct = 0;
            next.rate_limit_hits = next.rate_limit_hits.saturating_add(1);
        } else {
            let cost = Self::estimated_cost_pct(complexity);
            next.available_pct = next.available_pct.saturating_sub(cost);
        }
        next
    }

    pub fn set_quota(state: &QuotaState, pct: u8, now_unix: u64) -> QuotaState {
        let mut next = state.clone();
        next.available_pct = pct.min(100);
        next.last_updated_unix = now_unix;
        next
    }

    /// Applies persisted live quotas onto static provider profiles before routing.
    pub fn apply_to_profiles(
        profiles: &[ProviderProfile],
        quotas: &[QuotaState],
    ) -> Vec<ProviderProfile> {
        let map: HashMap<&str, u8> = quotas
            .iter()
            .map(|q| (q.provider_id.as_str(), q.available_pct.min(100)))
            .collect();

        profiles
            .iter()
            .cloned()
            .map(|mut p| {
                if let Some(&pct) = map.get(p.id.as_str()) {
                    p.available_quota_pct = pct;
                }
                p
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deducts_quota_by_complexity_and_zeroes_on_rate_limit() {
        let profiles = ProviderProfile::default_reference_profiles();
        let initial = QuotaBalancer::initial_for(&profiles[0], 100);
        assert_eq!(initial.available_pct, 70);

        let after_light = QuotaBalancer::record_launch(&initial, TaskComplexity::Light, false, 110);
        assert_eq!(after_light.available_pct, 67);
        assert_eq!(after_light.sessions_launched, 1);

        let after_std =
            QuotaBalancer::record_launch(&after_light, TaskComplexity::Standard, false, 120);
        assert_eq!(after_std.available_pct, 59);

        let after_deep = QuotaBalancer::record_launch(&after_std, TaskComplexity::Deep, false, 130);
        assert_eq!(after_deep.available_pct, 44);

        let exhausted = QuotaBalancer::record_launch(&after_deep, TaskComplexity::Light, true, 140);
        assert_eq!(exhausted.available_pct, 0);
        assert_eq!(exhausted.rate_limit_hits, 1);

        let reset = QuotaBalancer::set_quota(&exhausted, 120, 150);
        assert_eq!(reset.available_pct, 100);
    }

    #[test]
    fn applies_live_quotas_onto_provider_profiles() {
        let profiles = ProviderProfile::default_reference_profiles();
        let quotas = vec![QuotaState {
            provider_id: "antigravity".into(),
            available_pct: 12,
            sessions_launched: 4,
            rate_limit_hits: 0,
            last_updated_unix: 200,
        }];
        let merged = QuotaBalancer::apply_to_profiles(&profiles, &quotas);
        assert_eq!(merged[0].available_quota_pct, 12);
        assert_eq!(merged[1].available_quota_pct, 70);
    }
}
