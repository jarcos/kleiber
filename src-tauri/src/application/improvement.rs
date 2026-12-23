use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::application::kanban::{read_project_memory, save_project_memory};
use crate::application::ports::{
    MemoryStore, ProjectRepository, SkillSyncStore, TelemetryRepository,
};
use crate::domain::gate::GateVerdict;
use crate::domain::routing::TaskComplexity;
use crate::domain::session::SessionRecord;
use crate::domain::skills::{SkillCatalog, SkillTarget};
use crate::domain::telemetry::{
    ImprovementProposal, ModelPerformanceSummary, ProposalKind, ProposalStatus,
    SelfImprovementAnalyzer, TelemetryRecord,
};

/// Dashboard overview of real execution telemetry and pending self-improvement proposals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryOverview {
    pub total_runs: u32,
    pub pass_rate_pct: u8,
    pub total_mcp_tokens_saved: u64,
    pub by_model: Vec<ModelPerformanceSummary>,
    pub proposals: Vec<ImprovementProposal>,
}

/// Report produced after syncing Kleiber's portable `SKILL.md` files into a workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSyncReport {
    pub project_id: String,
    pub skills_synced: usize,
    pub files_written: Vec<String>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Records structured telemetry for a verified session and refreshes self-improvement proposals.
pub fn record_session_telemetry(
    repo: &dyn TelemetryRepository,
    session: &SessionRecord,
    complexity: TaskComplexity,
    verdict: GateVerdict,
    failure_reason: Option<String>,
) -> Result<TelemetryRecord, String> {
    let now = now_unix();
    let duration_secs = now.saturating_sub(session.started_at_unix);
    let failed_before = repo
        .list_telemetry()?
        .iter()
        .any(|r| r.task_id == session.task_id && r.gate_ran && !r.gate_passed_first_try);
    let record = TelemetryRecord {
        id: format!("tel-{}-{now}", session.id),
        project_id: session.project_id.clone(),
        task_id: session.task_id.clone(),
        provider_id: session.provider_id.clone(),
        provider_name: session.provider_name.clone(),
        model: session.model.clone(),
        complexity,
        gate_ran: verdict != GateVerdict::NotConfigured,
        gate_passed_first_try: verdict == GateVerdict::Passed && !failed_before,
        estimated_mcp_tokens_saved: session.estimated_mcp_tokens_saved,
        rtk_enabled: session.rtk_enabled,
        duration_secs,
        failure_reason,
        recorded_at_unix: now,
    };
    repo.save_telemetry(&record)?;
    let _ = evaluate_improvement_proposals(repo)?;
    Ok(record)
}

/// Computes aggregated telemetry metrics per model and lists all proposals (pending first).
pub fn get_telemetry_overview(repo: &dyn TelemetryRepository) -> Result<TelemetryOverview, String> {
    let records = repo.list_telemetry()?;
    let mut proposals = repo.list_proposals()?;
    proposals.sort_by_key(|p| match p.status {
        ProposalStatus::Pending => 0,
        ProposalStatus::Approved => 1,
        ProposalStatus::Dismissed => 2,
    });

    let total_runs = records.iter().filter(|r| r.gate_ran).count() as u32;
    let passed_runs = records.iter().filter(|r| r.gate_passed_first_try).count() as u32;
    let pass_rate_pct = (passed_runs * 100)
        .checked_div(total_runs)
        .map_or(0, |pct| pct.min(100) as u8);
    let total_mcp_tokens_saved: u64 = records
        .iter()
        .map(|r| u64::from(r.estimated_mcp_tokens_saved))
        .sum();
    let by_model = SelfImprovementAnalyzer::summarize_performance(&records);

    Ok(TelemetryOverview {
        total_runs,
        pass_rate_pct,
        total_mcp_tokens_saved,
        by_model,
        proposals,
    })
}

/// Runs the deterministic self-improvement analyzer over persisted telemetry and stores new proposals.
pub fn evaluate_improvement_proposals(
    repo: &dyn TelemetryRepository,
) -> Result<Vec<ImprovementProposal>, String> {
    let records = repo.list_telemetry()?;
    let existing = repo.list_proposals()?;
    let generated = SelfImprovementAnalyzer::analyze_proposals(&records, &existing, now_unix());
    for proposal in &generated {
        repo.save_proposal(proposal)?;
    }
    Ok(generated)
}

/// Approves or dismisses an orchestrator proposal in 1 click.
/// When an `UpdateMemoryRule` proposal is approved, the guardrail is appended directly to `MEMORY.md`.
pub fn decide_proposal(
    repo: &dyn TelemetryRepository,
    projects: &dyn ProjectRepository,
    memory: &dyn MemoryStore,
    proposal_id: &str,
    approve: bool,
) -> Result<ImprovementProposal, String> {
    let mut proposal = repo
        .find_proposal_by_id(proposal_id)?
        .ok_or_else(|| format!("proposal '{proposal_id}' does not exist"))?;

    proposal.status = if approve {
        ProposalStatus::Approved
    } else {
        ProposalStatus::Dismissed
    };
    repo.save_proposal(&proposal)?;

    if approve && proposal.kind == ProposalKind::UpdateMemoryRule {
        let current = read_project_memory(projects, memory, &proposal.project_id)?;
        let mut next = current.content.trim_end().to_string();
        if !next.is_empty() {
            next.push('\n');
        }
        next.push_str(&format!("- [Rule] {}\n", proposal.suggested_change));
        save_project_memory(projects, memory, &proposal.project_id, &next)?;
    }

    Ok(proposal)
}

/// Syncs Kleiber's canonical portable `SKILL.md` files into both `.claude/skills/` and `.agent/skills/`.
pub fn sync_project_skills(
    projects: &dyn ProjectRepository,
    store: &dyn SkillSyncStore,
    project_id: &str,
) -> Result<SkillSyncReport, String> {
    let project = projects
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;

    let skills = SkillCatalog::built_in_skills();
    let mut files_written = Vec::new();
    for skill in &skills {
        let content = SkillCatalog::render_skill_markdown(skill);
        for target in SkillTarget::all() {
            let rel = target.relative_path_for(&skill.slug);
            let written = store.write_skill_file(project.relative_path(), &rel, &content)?;
            files_written.push(written);
        }
    }

    Ok(SkillSyncReport {
        project_id: project.id().to_string(),
        skills_synced: skills.len(),
        files_written,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::routing::{ModelEffort, ProviderKind};
    use crate::domain::session::{ExecutionMode, SessionStatus};

    struct FakeTelemetryRepo {
        records: Mutex<Vec<TelemetryRecord>>,
        proposals: Mutex<Vec<ImprovementProposal>>,
    }
    impl TelemetryRepository for FakeTelemetryRepo {
        fn list_telemetry(&self) -> Result<Vec<TelemetryRecord>, String> {
            Ok(self.records.lock().unwrap().clone())
        }
        fn save_telemetry(&self, record: &TelemetryRecord) -> Result<(), String> {
            self.records.lock().unwrap().push(record.clone());
            Ok(())
        }
        fn list_proposals(&self) -> Result<Vec<ImprovementProposal>, String> {
            Ok(self.proposals.lock().unwrap().clone())
        }
        fn find_proposal_by_id(&self, id: &str) -> Result<Option<ImprovementProposal>, String> {
            Ok(self
                .proposals
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id == id)
                .cloned())
        }
        fn save_proposal(&self, proposal: &ImprovementProposal) -> Result<(), String> {
            let mut g = self.proposals.lock().unwrap();
            g.retain(|p| p.id != proposal.id);
            g.push(proposal.clone());
            Ok(())
        }
    }

    struct FakeProjects(Vec<Project>);
    impl ProjectRepository for FakeProjects {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(self.0.clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self.0.iter().find(|p| p.id() == id).cloned())
        }
        fn save(&self, _: &Project) -> Result<(), String> {
            Ok(())
        }
    }

    struct FakeMemory(Mutex<String>);
    impl MemoryStore for FakeMemory {
        fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some(self.0.lock().unwrap().clone()))
        }
        fn save_memory(&self, _: &str, c: &str) -> Result<(), String> {
            *self.0.lock().unwrap() = c.to_string();
            Ok(())
        }
        fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
            Ok("kanban.md".into())
        }
    }

    struct FakeSkills(Mutex<Vec<String>>);
    impl SkillSyncStore for FakeSkills {
        fn write_skill_file(&self, base: &str, rel: &str, _: &str) -> Result<String, String> {
            let full = format!("{base}/{rel}");
            self.0.lock().unwrap().push(full.clone());
            Ok(full)
        }
    }

    fn sample_session(id: &str) -> SessionRecord {
        SessionRecord {
            id: id.into(),
            project_id: "p1".into(),
            task_id: "t1".into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: ModelEffort::Medium,
            mode: ExecutionMode::Orchestrator,
            status: SessionStatus::Failed,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            log_path: "s.jsonl".into(),
            tmux_session: None,
            command_preview: "claude".into(),
            started_at_unix: 100,
            finished_at_unix: Some(150),
            exit_code: Some(1),
            output_summary: "clippy failed".into(),
            worktree_path: None,
        }
    }

    #[test]
    fn only_a_first_gate_pass_counts_as_first_try() {
        let repo = FakeTelemetryRepo {
            records: Mutex::new(vec![]),
            proposals: Mutex::new(vec![]),
        };
        let record = |task: &str, session: &str, verdict| {
            let mut run = sample_session(session);
            run.task_id = task.into();
            record_session_telemetry(&repo, &run, TaskComplexity::Standard, verdict, None).unwrap()
        };
        assert!(!record("no-gate", "s0", GateVerdict::NotConfigured).gate_passed_first_try);
        assert_eq!(get_telemetry_overview(&repo).unwrap().total_runs, 0);

        assert!(!record("retried", "s1", GateVerdict::Failed).gate_passed_first_try);
        assert!(!record("retried", "s2", GateVerdict::Passed).gate_passed_first_try);
        assert!(record("clean", "s3", GateVerdict::Passed).gate_passed_first_try);

        let overview = get_telemetry_overview(&repo).unwrap();
        assert_eq!((overview.total_runs, overview.pass_rate_pct), (3, 33));
        assert_eq!(overview.by_model[0].total_runs, 3);
        assert_eq!(overview.total_mcp_tokens_saved, 4 * 38_000);
        assert!(
            overview.proposals.is_empty(),
            "one task that needed a retry is not a pattern"
        );
    }

    #[test]
    fn records_telemetry_generates_proposals_applies_memory_rule_and_syncs_skills() {
        let repo = FakeTelemetryRepo {
            records: Mutex::new(vec![]),
            proposals: Mutex::new(vec![]),
        };
        let projects = FakeProjects(vec![Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap()]);
        let memory = FakeMemory(Mutex::new("# MEMORY.md\n".into()));

        assert_eq!(get_telemetry_overview(&repo).unwrap().total_runs, 0);

        record_session_telemetry(
            &repo,
            &sample_session("s1"),
            TaskComplexity::Standard,
            GateVerdict::Failed,
            Some("clippy warning".into()),
        )
        .unwrap();
        record_session_telemetry(
            &repo,
            &SessionRecord {
                task_id: "t2".into(),
                ..sample_session("s2")
            },
            TaskComplexity::Standard,
            GateVerdict::Failed,
            Some("clippy warning".into()),
        )
        .unwrap();

        let overview = get_telemetry_overview(&repo).unwrap();
        assert_eq!(overview.total_runs, 2);
        assert_eq!(overview.pass_rate_pct, 0);
        assert_eq!(overview.total_mcp_tokens_saved, 76_000);
        assert_eq!(overview.proposals.len(), 2);

        let mem_prop = overview
            .proposals
            .iter()
            .find(|p| p.kind == ProposalKind::UpdateMemoryRule)
            .unwrap();
        let approved = decide_proposal(&repo, &projects, &memory, &mem_prop.id, true).unwrap();
        assert_eq!(approved.status, ProposalStatus::Approved);
        assert!(memory.0.lock().unwrap().contains("clippy warning"));

        let esc_prop = overview
            .proposals
            .iter()
            .find(|p| p.kind == ProposalKind::EscalateTier)
            .unwrap();
        let dismissed = decide_proposal(&repo, &projects, &memory, &esc_prop.id, false).unwrap();
        assert_eq!(dismissed.status, ProposalStatus::Dismissed);
        assert!(decide_proposal(&repo, &projects, &memory, "missing", true).is_err());

        let skills_store = FakeSkills(Mutex::new(vec![]));
        let sync = sync_project_skills(&projects, &skills_store, "p1").unwrap();
        assert_eq!(sync.skills_synced, 4);
        assert_eq!(sync.files_written.len(), 8);
        assert!(sync_project_skills(&projects, &skills_store, "missing").is_err());
    }
}
