use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::domain::routing::TaskComplexity;

/// Structured post-session telemetry record used for model performance analysis and self-improvement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryRecord {
    pub id: String,
    pub project_id: String,
    pub task_id: String,
    pub provider_id: String,
    pub provider_name: String,
    pub model: String,
    pub complexity: TaskComplexity,
    /// False when the project had no gate to run: such a session proves nothing about the model.
    #[serde(default = "gate_ran_by_default")]
    pub gate_ran: bool,
    /// The gate passed and no earlier run of the same task had failed it.
    pub gate_passed_first_try: bool,
    pub estimated_mcp_tokens_saved: u32,
    pub rtk_enabled: bool,
    pub duration_secs: u64,
    pub failure_reason: Option<String>,
    pub recorded_at_unix: u64,
}

fn gate_ran_by_default() -> bool {
    true
}

/// Aggregated performance metrics grouped by provider, model, and complexity tier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPerformanceSummary {
    pub provider_id: String,
    pub provider_name: String,
    pub model: String,
    pub complexity: TaskComplexity,
    pub total_runs: u32,
    pub passed_runs: u32,
    pub pass_rate_pct: u8,
    pub total_mcp_tokens_saved: u64,
    pub avg_duration_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalKind {
    EscalateTier,
    DowngradeTier,
    UpdateMemoryRule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Pending,
    Approved,
    Dismissed,
}

/// Human-approved improvement proposal derived deterministically from real execution telemetry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImprovementProposal {
    pub id: String,
    pub project_id: String,
    pub kind: ProposalKind,
    pub title: String,
    pub rationale: String,
    pub suggested_change: String,
    pub status: ProposalStatus,
    pub created_at_unix: u64,
}

/// Pure domain service analyzing execution telemetry and proposing auditable improvements.
pub struct SelfImprovementAnalyzer;

impl SelfImprovementAnalyzer {
    pub fn summarize_performance(records: &[TelemetryRecord]) -> Vec<ModelPerformanceSummary> {
        type Key<'a> = (&'a str, &'a str, &'a str, TaskComplexity);
        let mut buckets: HashMap<Key<'_>, (u32, u32, u64, u64)> = HashMap::new();

        for r in records.iter().filter(|r| r.gate_ran) {
            let entry = buckets
                .entry((&r.provider_id, &r.provider_name, &r.model, r.complexity))
                .or_insert((0, 0, 0, 0));
            entry.0 += 1;
            if r.gate_passed_first_try {
                entry.1 += 1;
            }
            entry.2 += u64::from(r.estimated_mcp_tokens_saved);
            entry.3 += r.duration_secs;
        }

        let mut summaries: Vec<ModelPerformanceSummary> = buckets
            .into_iter()
            .map(
                |(
                    (provider_id, provider_name, model, complexity),
                    (total, passed, saved, duration),
                )| {
                    let pass_rate_pct = ((passed * 100) / total.max(1)).min(100) as u8;
                    let avg_duration_secs = duration / u64::from(total.max(1));
                    ModelPerformanceSummary {
                        provider_id: provider_id.to_string(),
                        provider_name: provider_name.to_string(),
                        model: model.to_string(),
                        complexity,
                        total_runs: total,
                        passed_runs: passed,
                        pass_rate_pct,
                        total_mcp_tokens_saved: saved,
                        avg_duration_secs,
                    }
                },
            )
            .collect();

        summaries.sort_by(|a, b| {
            b.total_runs
                .cmp(&a.total_runs)
                .then_with(|| a.provider_id.cmp(&b.provider_id))
                .then_with(|| a.model.cmp(&b.model))
        });
        summaries
    }

    /// Generates new proposals without duplicating already-existing proposals of the same kind per project.
    pub fn analyze_proposals(
        records: &[TelemetryRecord],
        existing: &[ImprovementProposal],
        now_unix: u64,
    ) -> Vec<ImprovementProposal> {
        let mut by_project: HashMap<&str, Vec<&TelemetryRecord>> = HashMap::new();
        for rec in records {
            by_project.entry(&rec.project_id).or_default().push(rec);
        }

        let mut projects: Vec<&str> = by_project.keys().copied().collect();
        projects.sort_unstable();

        let mut proposals = Vec::new();
        for project_id in projects {
            let proj_records = &by_project[project_id];

            // Rule 1: Repeated Light/Standard gate failures -> escalate tier
            let low_tier_failures = proj_records
                .iter()
                .filter(|r| {
                    r.gate_ran
                        && !r.gate_passed_first_try
                        && matches!(
                            r.complexity,
                            TaskComplexity::Light | TaskComplexity::Standard
                        )
                })
                .map(|r| r.task_id.as_str())
                .collect::<HashSet<_>>()
                .len();
            if low_tier_failures >= 2
                && !Self::has_existing(existing, project_id, ProposalKind::EscalateTier)
            {
                proposals.push(ImprovementProposal {
                    id: format!("prop-{project_id}-escalate-{now_unix}"),
                    project_id: project_id.to_string(),
                    kind: ProposalKind::EscalateTier,
                    title: format!("Escalate routing tier for '{project_id}'"),
                    rationale: format!(
                        "{low_tier_failures} Light/Standard tasks failed the verification gate on first try."
                    ),
                    suggested_change:
                        "Route tricky modules in this project one tier higher (Standard -> Deep)."
                            .to_string(),
                    status: ProposalStatus::Pending,
                    created_at_unix: now_unix,
                });
            }

            // Rule 2: Deep tier tasks passing fast on first try -> downgrade tier to save quota
            let fast_deep_passes = proj_records
                .iter()
                .filter(|r| {
                    r.gate_passed_first_try
                        && r.complexity == TaskComplexity::Deep
                        && r.duration_secs <= 120
                })
                .count();
            if fast_deep_passes >= 2
                && !Self::has_existing(existing, project_id, ProposalKind::DowngradeTier)
            {
                proposals.push(ImprovementProposal {
                    id: format!("prop-{project_id}-downgrade-{now_unix}"),
                    project_id: project_id.to_string(),
                    kind: ProposalKind::DowngradeTier,
                    title: format!("Downgrade routine Deep tasks in '{project_id}'"),
                    rationale: format!(
                        "{fast_deep_passes} Deep runs passed the gate on first try in <= 120s."
                    ),
                    suggested_change:
                        "Downgrade similar tasks to Standard tier to preserve flagship subscription quota."
                            .to_string(),
                    status: ProposalStatus::Pending,
                    created_at_unix: now_unix,
                });
            }

            // Rule 3: Repeated identical failure reason -> capture permanent rule in MEMORY.md
            let mut reason_counts: HashMap<&str, usize> = HashMap::new();
            for r in proj_records {
                if let Some(reason) = r.failure_reason.as_deref().map(str::trim) {
                    if !reason.is_empty() {
                        *reason_counts.entry(reason).or_insert(0) += 1;
                    }
                }
            }
            if let Some((repeated_reason, count)) = reason_counts
                .into_iter()
                .filter(|(_, c)| *c >= 2)
                .max_by_key(|(_, c)| *c)
            {
                if !Self::has_existing(existing, project_id, ProposalKind::UpdateMemoryRule) {
                    proposals.push(ImprovementProposal {
                        id: format!("prop-{project_id}-memory-{now_unix}"),
                        project_id: project_id.to_string(),
                        kind: ProposalKind::UpdateMemoryRule,
                        title: format!("Record recurring pitfall in '{project_id}' MEMORY.md"),
                        rationale: format!(
                            "Failure '{repeated_reason}' occurred {count} times across recent sessions."
                        ),
                        suggested_change: format!(
                            "Guardrail: avoid recurring failure ({repeated_reason}) before running .gate."
                        ),
                        status: ProposalStatus::Pending,
                        created_at_unix: now_unix,
                    });
                }
            }
        }

        proposals
    }

    fn has_existing(
        existing: &[ImprovementProposal],
        project_id: &str,
        kind: ProposalKind,
    ) -> bool {
        existing
            .iter()
            .any(|p| p.project_id == project_id && p.kind == kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record(
        id: &str,
        complexity: TaskComplexity,
        passed: bool,
        duration_secs: u64,
        reason: Option<&str>,
    ) -> TelemetryRecord {
        TelemetryRecord {
            id: id.into(),
            project_id: "p1".into(),
            task_id: format!("t-{id}"),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            model: if complexity == TaskComplexity::Deep {
                "opus".into()
            } else {
                "sonnet".into()
            },
            complexity,
            gate_ran: true,
            gate_passed_first_try: passed,
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            duration_secs,
            failure_reason: reason.map(str::to_string),
            recorded_at_unix: 1000,
        }
    }

    #[test]
    fn summarizes_model_performance_and_generates_deduplicated_proposals() {
        let records = vec![
            sample_record(
                "1",
                TaskComplexity::Standard,
                false,
                90,
                Some("clippy lint"),
            ),
            sample_record(
                "2",
                TaskComplexity::Standard,
                false,
                110,
                Some("clippy lint"),
            ),
            sample_record("3", TaskComplexity::Deep, true, 60, None),
            sample_record("4", TaskComplexity::Deep, true, 80, None),
        ];

        let summary = SelfImprovementAnalyzer::summarize_performance(&records);
        assert_eq!(summary.len(), 2);
        let deep = summary
            .iter()
            .find(|s| s.complexity == TaskComplexity::Deep)
            .unwrap();
        assert_eq!(deep.pass_rate_pct, 100);
        assert_eq!(deep.avg_duration_secs, 70);
        assert_eq!(deep.total_mcp_tokens_saved, 76_000);

        let proposals = SelfImprovementAnalyzer::analyze_proposals(&records, &[], 5000);
        assert_eq!(proposals.len(), 3);
        assert!(proposals
            .iter()
            .any(|p| p.kind == ProposalKind::EscalateTier));
        assert!(proposals
            .iter()
            .any(|p| p.kind == ProposalKind::DowngradeTier));
        assert!(proposals
            .iter()
            .any(|p| p.kind == ProposalKind::UpdateMemoryRule));

        let deduped = SelfImprovementAnalyzer::analyze_proposals(&records, &proposals, 6000);
        assert!(deduped.is_empty());
    }
}
