use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::domain::routing::{ProviderProfile, TaskComplexity};

/// Rolling 5-hour burst quota window in seconds.
pub const WINDOW_5H_SECS: u64 = 5 * 3600;

/// Rolling 7-day weekly quota window in seconds.
pub const WINDOW_WEEKLY_SECS: u64 = 7 * 24 * 3600;

/// Tracked remaining quota across both rolling 5-hour and weekly limits for a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaState {
    pub provider_id: String,
    /// Effective remaining capacity: `min(window_5h_pct, weekly_pct)`, used by routing.
    pub available_pct: u8,
    /// Remaining capacity in the rolling 5-hour burst window (0..=100).
    pub window_5h_pct: u8,
    /// Unix timestamp (seconds) when the active 5-hour window resets (0 when full/idle).
    pub window_5h_reset_unix: u64,
    /// Remaining capacity in the rolling 7-day weekly window (0..=100).
    pub weekly_pct: u8,
    /// Unix timestamp (seconds) when the active weekly window resets (0 when full/idle).
    pub weekly_reset_unix: u64,
    pub sessions_launched: u32,
    pub rate_limit_hits: u32,
    pub last_updated_unix: u64,
}

/// Live quota snapshot returned by a provider CLI probe (e.g. `agy usage --json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaReading {
    pub window_5h_pct: u8,
    pub window_5h_reset_unix: u64,
    pub weekly_pct: u8,
    pub weekly_reset_unix: u64,
}

/// Parses an RFC-3339 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`) into Unix epoch seconds.
pub fn parse_utc_rfc3339_to_unix(iso: &str) -> Option<u64> {
    let trimmed = iso.trim().strip_suffix('Z')?;
    let (date_part, time_part) = trimmed.split_once('T')?;
    let mut d = date_part.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: u32 = d.next()?.parse().ok()?;
    let day: u32 = d.next()?.parse().ok()?;
    if d.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let time_clean = time_part.split('.').next().unwrap_or(time_part);
    let mut t = time_clean.split(':');
    let hour: u64 = t.next()?.parse().ok()?;
    let minute: u64 = t.next()?.parse().ok()?;
    let second: u64 = t.next()?.parse().ok()?;
    if t.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    // Howard Hinnant civil-from-days inverse algorithm (UTC days since 1970-01-01).
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let m = u64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + u64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + (doe as i64) - 719_468;
    if days < 0 {
        return None;
    }
    Some((days as u64) * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// Parses structured JSON output from `agy usage --json` into a dual-window `QuotaReading`.
pub fn parse_agy_usage_json(raw: &str) -> Result<QuotaReading, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("invalid agy usage JSON: {e}"))?;
    let groups = parsed
        .pointer("/command/data/groups")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "agy usage JSON missing command.data.groups".to_string())?;

    let group = groups
        .iter()
        .find(|g| {
            g.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.to_ascii_lowercase().contains("gemini"))
        })
        .or_else(|| groups.first())
        .ok_or_else(|| "agy usage JSON contains no quota groups".to_string())?;

    let buckets = group
        .get("buckets")
        .and_then(|b| b.as_array())
        .ok_or_else(|| "agy usage group missing buckets".to_string())?;

    let mut reading = QuotaReading {
        window_5h_pct: 100,
        window_5h_reset_unix: 0,
        weekly_pct: 100,
        weekly_reset_unix: 0,
    };
    let mut found_any = false;

    for bucket in buckets {
        let window = bucket.get("window").and_then(|w| w.as_str()).unwrap_or("");
        let fraction = bucket
            .get("remaining_fraction")
            .and_then(|f| f.as_f64())
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        let pct = (fraction * 100.0).round() as u8;
        let reset_unix = bucket
            .get("reset_time")
            .and_then(|r| r.as_str())
            .and_then(parse_utc_rfc3339_to_unix)
            .unwrap_or(0);

        match window {
            "5h" => {
                reading.window_5h_pct = pct;
                reading.window_5h_reset_unix = reset_unix;
                found_any = true;
            }
            "weekly" => {
                reading.weekly_pct = pct;
                reading.weekly_reset_unix = reset_unix;
                found_any = true;
            }
            _ => {}
        }
    }

    if !found_any {
        return Err("agy usage group had no recognized 5h/weekly buckets".to_string());
    }
    Ok(reading)
}

/// Formats a waiting time as `2d 7h`, `2h 15m` or `5m`.
pub fn format_wait(secs: u64) -> String {
    let minutes = secs.div_ceil(60).max(1);
    let (days, hours, mins) = (minutes / 1440, (minutes % 1440) / 60, minutes % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

/// Pure domain service managing dual-window quota accounting across any number of providers.
pub struct QuotaBalancer;

impl QuotaBalancer {
    pub fn estimated_5h_cost_pct(complexity: TaskComplexity) -> u8 {
        match complexity {
            TaskComplexity::Light => 3,
            TaskComplexity::Standard => 10,
            TaskComplexity::Deep => 20,
        }
    }

    pub fn estimated_weekly_cost_pct(complexity: TaskComplexity) -> u8 {
        match complexity {
            TaskComplexity::Light => 1,
            TaskComplexity::Standard => 3,
            TaskComplexity::Deep => 6,
        }
    }

    pub fn initial_for(profile: &ProviderProfile, now_unix: u64) -> QuotaState {
        let pct = profile.available_quota_pct.min(100);
        QuotaState {
            provider_id: profile.id.clone(),
            available_pct: pct,
            window_5h_pct: pct,
            window_5h_reset_unix: 0,
            weekly_pct: pct,
            weekly_reset_unix: 0,
            sessions_launched: 0,
            rate_limit_hits: 0,
            last_updated_unix: now_unix,
        }
    }

    /// Auto-resets any rolling window whose reset deadline has elapsed.
    pub fn refresh_windows(state: &QuotaState, now_unix: u64) -> QuotaState {
        let mut next = state.clone();
        if next.window_5h_reset_unix > 0 && now_unix >= next.window_5h_reset_unix {
            next.window_5h_pct = 100;
            next.window_5h_reset_unix = 0;
        }
        if next.weekly_reset_unix > 0 && now_unix >= next.weekly_reset_unix {
            next.weekly_pct = 100;
            next.weekly_reset_unix = 0;
        }
        next.window_5h_pct = next.window_5h_pct.min(100);
        next.weekly_pct = next.weekly_pct.min(100);
        next.available_pct = next.window_5h_pct.min(next.weekly_pct);
        next
    }

    pub fn record_launch(
        state: &QuotaState,
        complexity: TaskComplexity,
        rate_limited: bool,
        now_unix: u64,
    ) -> QuotaState {
        let mut next = Self::refresh_windows(state, now_unix);
        next.sessions_launched = next.sessions_launched.saturating_add(1);
        next.last_updated_unix = now_unix;

        if next.window_5h_reset_unix == 0 {
            next.window_5h_reset_unix = now_unix.saturating_add(WINDOW_5H_SECS);
        }
        if next.weekly_reset_unix == 0 {
            next.weekly_reset_unix = now_unix.saturating_add(WINDOW_WEEKLY_SECS);
        }

        if rate_limited {
            next.window_5h_pct = 0;
            next.rate_limit_hits = next.rate_limit_hits.saturating_add(1);
        } else {
            next.window_5h_pct = next
                .window_5h_pct
                .saturating_sub(Self::estimated_5h_cost_pct(complexity));
            next.weekly_pct = next
                .weekly_pct
                .saturating_sub(Self::estimated_weekly_cost_pct(complexity));
        }

        next.available_pct = next.window_5h_pct.min(next.weekly_pct);
        next
    }

    /// Manually calibrates or resets the 5-hour and weekly quota percentages.
    pub fn set_window_quotas(
        state: &QuotaState,
        window_5h_pct: u8,
        weekly_pct: u8,
        now_unix: u64,
    ) -> QuotaState {
        let mut next = Self::refresh_windows(state, now_unix);
        next.window_5h_pct = window_5h_pct.min(100);
        next.weekly_pct = weekly_pct.min(100);

        if next.window_5h_pct == 100 {
            next.window_5h_reset_unix = 0;
        } else if next.window_5h_reset_unix == 0 {
            next.window_5h_reset_unix = now_unix.saturating_add(WINDOW_5H_SECS);
        }

        if next.weekly_pct == 100 {
            next.weekly_reset_unix = 0;
        } else if next.weekly_reset_unix == 0 {
            next.weekly_reset_unix = now_unix.saturating_add(WINDOW_WEEKLY_SECS);
        }

        next.available_pct = next.window_5h_pct.min(next.weekly_pct);
        next.last_updated_unix = now_unix;
        next
    }

    /// Applies an authoritative live quota reading from a provider CLI probe.
    pub fn apply_live_reading(
        state: &QuotaState,
        reading: &QuotaReading,
        now_unix: u64,
    ) -> QuotaState {
        let mut next = state.clone();
        next.window_5h_pct = reading.window_5h_pct.min(100);
        next.window_5h_reset_unix = reading.window_5h_reset_unix;
        next.weekly_pct = reading.weekly_pct.min(100);
        next.weekly_reset_unix = reading.weekly_reset_unix;
        next.available_pct = next.window_5h_pct.min(next.weekly_pct);
        next.last_updated_unix = now_unix;
        next
    }

    /// Earliest moment an exhausted provider recovers, when a reset time is known.
    pub fn next_available_unix(states: &[QuotaState]) -> Option<u64> {
        states
            .iter()
            .filter(|s| s.available_pct == 0)
            .filter_map(|s| {
                // Every exhausted window must reset before the provider is usable again.
                let five = (s.window_5h_pct == 0).then_some(s.window_5h_reset_unix);
                let week = (s.weekly_pct == 0).then_some(s.weekly_reset_unix);
                let resets: Vec<u64> = [five, week].into_iter().flatten().collect();
                if resets.contains(&0) {
                    None
                } else {
                    resets.into_iter().max()
                }
            })
            .min()
    }

    /// Applies persisted effective live quotas onto static provider profiles before routing.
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
    fn reports_when_the_first_exhausted_provider_becomes_available_again() {
        let state =
            |id: &str, five: u8, five_reset: u64, weekly: u8, weekly_reset: u64| QuotaState {
                provider_id: id.into(),
                available_pct: five.min(weekly),
                window_5h_pct: five,
                window_5h_reset_unix: five_reset,
                weekly_pct: weekly,
                weekly_reset_unix: weekly_reset,
                sessions_launched: 0,
                rate_limit_hits: 0,
                last_updated_unix: 0,
            };
        // Both windows exhausted: the provider waits for the later one.
        let states = [state("a", 0, 500, 0, 900), state("b", 0, 700, 40, 2_000)];
        assert_eq!(QuotaBalancer::next_available_unix(&states), Some(700));
        assert_eq!(
            QuotaBalancer::next_available_unix(&[state("a", 0, 0, 50, 0)]),
            None
        );
        assert_eq!(format_wait(8_100), "2h 15m");
        assert_eq!(format_wait(30), "1m");
        assert_eq!(format_wait(200_000), "2d 7h");
    }

    #[test]
    fn tracks_5h_and_weekly_windows_and_auto_resets_when_deadlines_pass() {
        let profiles = ProviderProfile::default_reference_profiles();
        let initial = QuotaBalancer::initial_for(&profiles[0], 1_000);
        assert_eq!(initial.available_pct, 100);
        assert_eq!(initial.window_5h_pct, 100);
        assert_eq!(initial.weekly_pct, 100);
        assert_eq!(initial.window_5h_reset_unix, 0);
        assert_eq!(initial.weekly_reset_unix, 0);

        let after_light =
            QuotaBalancer::record_launch(&initial, TaskComplexity::Light, false, 1_000);
        assert_eq!(after_light.window_5h_pct, 97);
        assert_eq!(after_light.weekly_pct, 99);
        assert_eq!(after_light.available_pct, 97);
        assert_eq!(after_light.window_5h_reset_unix, 1_000 + WINDOW_5H_SECS);
        assert_eq!(after_light.weekly_reset_unix, 1_000 + WINDOW_WEEKLY_SECS);
        assert_eq!(after_light.sessions_launched, 1);

        let after_std =
            QuotaBalancer::record_launch(&after_light, TaskComplexity::Standard, false, 1_100);
        assert_eq!(after_std.window_5h_pct, 87);
        assert_eq!(after_std.weekly_pct, 96);

        let after_deep =
            QuotaBalancer::record_launch(&after_std, TaskComplexity::Deep, false, 1_200);
        assert_eq!(after_deep.window_5h_pct, 67);
        assert_eq!(after_deep.weekly_pct, 90);
        assert_eq!(after_deep.available_pct, 67);

        let exhausted =
            QuotaBalancer::record_launch(&after_deep, TaskComplexity::Light, true, 1_300);
        assert_eq!(exhausted.window_5h_pct, 0);
        assert_eq!(exhausted.weekly_pct, 90);
        assert_eq!(exhausted.available_pct, 0);
        assert_eq!(exhausted.rate_limit_hits, 1);

        // After 5 hours pass, the 5h window resets to 100%, while weekly stays at 90%.
        let after_5h = QuotaBalancer::refresh_windows(&exhausted, 1_000 + WINDOW_5H_SECS + 1);
        assert_eq!(after_5h.window_5h_pct, 100);
        assert_eq!(after_5h.window_5h_reset_unix, 0);
        assert_eq!(after_5h.weekly_pct, 90);
        assert_eq!(after_5h.available_pct, 90);

        // After 7 days pass, the weekly window also resets to 100%.
        let after_week = QuotaBalancer::refresh_windows(&after_5h, 1_000 + WINDOW_WEEKLY_SECS + 1);
        assert_eq!(after_week.weekly_pct, 100);
        assert_eq!(after_week.weekly_reset_unix, 0);
        assert_eq!(after_week.available_pct, 100);
    }

    #[test]
    fn calibrates_and_resets_window_quotas_manually() {
        let profiles = ProviderProfile::default_reference_profiles();
        let initial = QuotaBalancer::initial_for(&profiles[0], 500);

        let calibrated = QuotaBalancer::set_window_quotas(&initial, 45, 72, 600);
        assert_eq!(calibrated.window_5h_pct, 45);
        assert_eq!(calibrated.weekly_pct, 72);
        assert_eq!(calibrated.available_pct, 45);
        assert_eq!(calibrated.window_5h_reset_unix, 600 + WINDOW_5H_SECS);
        assert_eq!(calibrated.weekly_reset_unix, 600 + WINDOW_WEEKLY_SECS);

        let weekly_bottleneck = QuotaBalancer::set_window_quotas(&calibrated, 90, 20, 700);
        assert_eq!(weekly_bottleneck.available_pct, 20);

        let reset = QuotaBalancer::set_window_quotas(&weekly_bottleneck, 120, 120, 800);
        assert_eq!(reset.window_5h_pct, 100);
        assert_eq!(reset.weekly_pct, 100);
        assert_eq!(reset.available_pct, 100);
        assert_eq!(reset.window_5h_reset_unix, 0);
        assert_eq!(reset.weekly_reset_unix, 0);
    }

    #[test]
    fn applies_live_quotas_onto_provider_profiles() {
        let profiles = ProviderProfile::default_reference_profiles();
        let quotas = vec![QuotaState {
            provider_id: "antigravity".into(),
            available_pct: 12,
            window_5h_pct: 12,
            window_5h_reset_unix: 19_000,
            weekly_pct: 64,
            weekly_reset_unix: 605_000,
            sessions_launched: 4,
            rate_limit_hits: 0,
            last_updated_unix: 200,
        }];
        let merged = QuotaBalancer::apply_to_profiles(&profiles, &quotas);
        assert_eq!(merged[0].available_quota_pct, 12);
        assert_eq!(merged[1].available_quota_pct, 100);
    }

    #[test]
    fn parses_agy_usage_json_and_utc_timestamps_accurately() {
        assert_eq!(parse_utc_rfc3339_to_unix("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_utc_rfc3339_to_unix("2026-12-08T01:02:55Z"),
            Some(1_796_691_775)
        );
        assert_eq!(parse_utc_rfc3339_to_unix("not-a-date"), None);
        assert_eq!(parse_utc_rfc3339_to_unix("2026-13-01T00:00:00Z"), None);
        assert_eq!(parse_utc_rfc3339_to_unix("2026-12-01T25:00:00Z"), None);

        let sample = r#"{
          "status": "SUCCESS",
          "command": {
            "name": "usage",
            "data": {
              "groups": [
                {
                  "name": "Gemini Models",
                  "buckets": [
                    {
                      "window": "weekly",
                      "remaining_fraction": 0.5638,
                      "reset_time": "2026-12-13T10:59:28Z"
                    },
                    {
                      "window": "5h",
                      "remaining_fraction": 0.4553,
                      "reset_time": "2026-12-08T01:02:55Z"
                    }
                  ]
                }
              ]
            }
          }
        }"#;

        let reading = parse_agy_usage_json(sample).unwrap();
        assert_eq!(reading.window_5h_pct, 46);
        assert_eq!(reading.weekly_pct, 56);
        assert_eq!(reading.window_5h_reset_unix, 1_796_691_775);
        assert!(reading.weekly_reset_unix > reading.window_5h_reset_unix);

        let profiles = ProviderProfile::default_reference_profiles();
        let initial = QuotaBalancer::initial_for(&profiles[0], 100);
        let synced = QuotaBalancer::apply_live_reading(&initial, &reading, 200);
        assert_eq!(synced.window_5h_pct, 46);
        assert_eq!(synced.weekly_pct, 56);
        assert_eq!(synced.available_pct, 46);

        assert!(parse_agy_usage_json("{").is_err());
        assert!(parse_agy_usage_json(r#"{"command":{"data":{"groups":[]}}}"#).is_err());
        assert!(parse_agy_usage_json(
            r#"{"command":{"data":{"groups":[{"name":"Gemini","buckets":[{"window":"other"}]}]}}}"#
        )
        .is_err());
    }
}
