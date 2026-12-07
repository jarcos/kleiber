use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::application::improvement::{
    decide_proposal, evaluate_improvement_proposals, get_telemetry_overview,
    record_session_telemetry, sync_project_skills, SkillSyncReport, TelemetryOverview,
};
use crate::application::kanban::{
    block_task, bootstrap_project_memory, create_task, export_project_kanban,
    import_tasks_from_source, list_tasks, move_task, save_project_memory, unblock_task,
    ImportSummary, KanbanFilter,
};
use crate::application::orchestrator::{run_autonomous_batch, BatchRunReport, BatchRunRequest};
use crate::application::portfolio::{
    change_project_phase, list_projects, register_project, RegisterProjectCommand,
};
use crate::application::ports::{
    GateRunner, MemoryStore, Notifier, RunnerResolver, SessionLogStore, SessionRepository,
    SkillSyncStore, TaskImporter, TaskRepository, WorkspaceInspector,
};
use crate::application::quota::{
    failover_session, list_provider_quotas, profiles_with_live_quotas, record_launch_quota,
    set_provider_quota, FailoverResult,
};
use crate::application::sessions::{
    launch_task_session, list_sessions, prepare_task_launch, read_session_logs, LaunchPlan,
    LaunchTaskInput, ProviderRuntimeSettings, SessionUseCaseContext,
};
use crate::application::system_health::{
    get_health_summary, recommend_model_for_task, HealthSummary,
};
use crate::application::verification::{verify_and_complete_session, VerificationOutcome};
use crate::domain::mcp::McpServerSpec;
use crate::domain::memory::MemoryDocument;
use crate::domain::project::{Project, ProjectPhase};
use crate::domain::quota::QuotaState;
use crate::domain::routing::{ModelRecommendation, ProviderProfile, TaskComplexity};
use crate::domain::session::{SessionLogEntry, SessionRecord, SessionStatus};
use crate::domain::task::{KanbanStatus, NewTaskInput, Task};
use crate::domain::telemetry::ImprovementProposal;
use crate::infrastructure::agents::executor::SystemProcessExecutor;
use crate::infrastructure::agents::registry::AgentRunnerRegistry;
use crate::infrastructure::agents::tmux::{capture_tmux_pane, send_tmux_keys};
use crate::infrastructure::config::LocalConfig;
use crate::infrastructure::git::gate_runner::ShellGateRunner;
use crate::infrastructure::importers::features_json::FeaturesJsonImporter;
use crate::infrastructure::importers::markdown_kanban::MarkdownKanbanImporter;
use crate::infrastructure::logs::jsonl_store::JsonlSessionLogStore;
use crate::infrastructure::memory::fs_store::FsMemoryStore;
use crate::infrastructure::memory::inspector::FsWorkspaceInspector;
use crate::infrastructure::notifications::ntfy::NtfyNotifier;
use crate::infrastructure::persistence::sqlite::SqliteRepository;
use crate::infrastructure::skills::fs_sync::FsSkillSyncStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportFormat {
    FeaturesJson,
    MarkdownKanban,
}

/// Shared application state wired at Tauri's composition root.
pub struct AppState {
    pub sqlite: Arc<SqliteRepository>,
    pub memory: Arc<dyn MemoryStore>,
    pub inspector: Arc<dyn WorkspaceInspector>,
    pub logs: Arc<dyn SessionLogStore>,
    pub runners: Arc<dyn RunnerResolver>,
    pub gate_runner: Arc<dyn GateRunner>,
    pub notifier: Arc<dyn Notifier>,
    pub skills: Arc<dyn SkillSyncStore>,
    pub max_prioritized: usize,
    pub providers: Vec<ProviderProfile>,
    pub provider_runtime: Vec<ProviderRuntimeSettings>,
    pub mcp_catalog: Vec<McpServerSpec>,
    pub use_rtk: bool,
}

impl AppState {
    pub fn from_config(cfg: &LocalConfig) -> Result<Self, String> {
        let sqlite = Arc::new(SqliteRepository::open_file(&cfg.database_path())?);
        let logs = Arc::new(JsonlSessionLogStore::new(cfg.logs_dir()));
        let runners = Arc::new(AgentRunnerRegistry::with_reference_adapters(
            cfg.ephemeral_mcp_dir(),
        ));
        Ok(Self {
            sqlite,
            memory: Arc::new(FsMemoryStore),
            inspector: Arc::new(FsWorkspaceInspector::system()),
            logs,
            runners,
            gate_runner: Arc::new(ShellGateRunner::system()),
            notifier: Arc::new(NtfyNotifier::system(
                cfg.ntfy_server.clone(),
                cfg.ntfy_topic.clone(),
            )),
            skills: Arc::new(FsSkillSyncStore),
            max_prioritized: cfg.max_prioritized_projects,
            providers: cfg.providers.clone(),
            provider_runtime: cfg.provider_runtime.clone(),
            mcp_catalog: cfg.mcp_catalog.clone(),
            use_rtk: cfg.use_rtk,
        })
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        let temp = std::env::temp_dir().join("kleiber-state-test");
        let cfg = LocalConfig::default();
        Self {
            sqlite: Arc::new(SqliteRepository::in_memory().unwrap()),
            memory: Arc::new(FsMemoryStore),
            inspector: Arc::new(FsWorkspaceInspector::system()),
            logs: Arc::new(JsonlSessionLogStore::new(temp.join("logs"))),
            runners: Arc::new(AgentRunnerRegistry::with_reference_adapters(
                temp.join("mcp"),
            )),
            gate_runner: Arc::new(ShellGateRunner::system()),
            notifier: Arc::new(NtfyNotifier::system(cfg.ntfy_server, cfg.ntfy_topic)),
            skills: Arc::new(FsSkillSyncStore),
            max_prioritized: cfg.max_prioritized_projects,
            providers: cfg.providers,
            provider_runtime: cfg.provider_runtime,
            mcp_catalog: cfg.mcp_catalog,
            use_rtk: cfg.use_rtk,
        }
    }

    pub fn live_providers(&self) -> Vec<ProviderProfile> {
        profiles_with_live_quotas(self.sqlite.as_ref(), &self.providers)
            .unwrap_or_else(|_| self.providers.clone())
    }

    pub fn session_context<'a>(
        &'a self,
        providers: &'a [ProviderProfile],
    ) -> SessionUseCaseContext<'a> {
        SessionUseCaseContext {
            projects: self.sqlite.as_ref(),
            tasks: self.sqlite.as_ref(),
            memory: self.memory.as_ref(),
            sessions: self.sqlite.as_ref(),
            logs: self.logs.as_ref(),
            runners: self.runners.as_ref(),
            providers,
            runtime_settings: &self.provider_runtime,
            mcp_catalog: &self.mcp_catalog,
            rtk_enabled: self.use_rtk,
        }
    }

    pub fn run_import(
        &self,
        project_id: &str,
        file_path: &str,
        format: ImportFormat,
    ) -> Result<ImportSummary, String> {
        let importer: Box<dyn TaskImporter> = match format {
            ImportFormat::FeaturesJson => Box::new(FeaturesJsonImporter),
            ImportFormat::MarkdownKanban => Box::new(MarkdownKanbanImporter),
        };
        import_tasks_from_source(
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            importer.as_ref(),
            project_id,
            file_path,
        )
    }
}

#[tauri::command]
pub fn get_health(state: State<'_, AppState>) -> HealthSummary {
    get_health_summary(state.live_providers())
}

#[tauri::command]
pub fn recommend_routing(
    state: State<'_, AppState>,
    complexity: TaskComplexity,
    providers: Option<Vec<ProviderProfile>>,
) -> Result<ModelRecommendation, String> {
    let live = state.live_providers();
    let pool = providers.as_deref().unwrap_or(&live);
    recommend_model_for_task(complexity, pool).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_list_projects(state: State<'_, AppState>) -> Result<Vec<Project>, String> {
    list_projects(state.sqlite.as_ref())
}

#[tauri::command]
pub fn cmd_register_project(
    state: State<'_, AppState>,
    command: RegisterProjectCommand,
) -> Result<Project, String> {
    let project = register_project(state.sqlite.as_ref(), command, state.max_prioritized)?;
    let _ = bootstrap_project_memory(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        state.inspector.as_ref(),
        project.id(),
        false,
    );
    Ok(project)
}

#[tauri::command]
pub fn cmd_change_project_phase(
    state: State<'_, AppState>,
    project_id: String,
    next_phase: ProjectPhase,
) -> Result<Project, String> {
    change_project_phase(
        state.sqlite.as_ref(),
        &project_id,
        next_phase,
        state.max_prioritized,
    )
}

#[tauri::command]
pub fn cmd_list_tasks(
    state: State<'_, AppState>,
    filter: KanbanFilter,
) -> Result<Vec<Task>, String> {
    list_tasks(state.sqlite.as_ref(), state.sqlite.as_ref(), &filter)
}

#[tauri::command]
pub fn cmd_create_task(state: State<'_, AppState>, input: NewTaskInput) -> Result<Task, String> {
    create_task(state.sqlite.as_ref(), state.sqlite.as_ref(), input)
}

#[tauri::command]
pub fn cmd_move_task(
    state: State<'_, AppState>,
    task_id: String,
    next_status: KanbanStatus,
) -> Result<Task, String> {
    move_task(state.sqlite.as_ref(), &task_id, next_status)
}

#[tauri::command]
pub fn cmd_block_task(
    state: State<'_, AppState>,
    task_id: String,
    reason: String,
) -> Result<Task, String> {
    block_task(state.sqlite.as_ref(), &task_id, &reason)
}

#[tauri::command]
pub fn cmd_unblock_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    unblock_task(state.sqlite.as_ref(), &task_id)
}

#[tauri::command]
pub fn cmd_import_tasks(
    state: State<'_, AppState>,
    project_id: String,
    file_path: String,
    format: ImportFormat,
) -> Result<ImportSummary, String> {
    state.run_import(&project_id, &file_path, format)
}

#[tauri::command]
pub fn cmd_read_memory(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<MemoryDocument, String> {
    bootstrap_project_memory(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        state.inspector.as_ref(),
        &project_id,
        false,
    )
}

#[tauri::command]
pub fn cmd_bootstrap_memory(
    state: State<'_, AppState>,
    project_id: String,
    overwrite: bool,
) -> Result<MemoryDocument, String> {
    bootstrap_project_memory(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        state.inspector.as_ref(),
        &project_id,
        overwrite,
    )
}

#[tauri::command]
pub fn cmd_save_memory(
    state: State<'_, AppState>,
    project_id: String,
    content: String,
) -> Result<MemoryDocument, String> {
    save_project_memory(
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        &project_id,
        &content,
    )
}

#[tauri::command]
pub fn cmd_export_kanban(state: State<'_, AppState>, project_id: String) -> Result<String, String> {
    export_project_kanban(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        &project_id,
    )
}

#[tauri::command]
pub fn cmd_prepare_task_launch(
    state: State<'_, AppState>,
    input: LaunchTaskInput,
) -> Result<LaunchPlan, String> {
    let live = state.live_providers();
    let ctx = state.session_context(&live);
    prepare_task_launch(&ctx, &input)
}

#[tauri::command]
pub fn cmd_launch_task_session(
    state: State<'_, AppState>,
    input: LaunchTaskInput,
) -> Result<SessionRecord, String> {
    let live = state.live_providers();
    let ctx = state.session_context(&live);
    let complexity = TaskRepository::find_by_id(state.sqlite.as_ref(), &input.task_id)?
        .map(|t| t.complexity())
        .unwrap_or(TaskComplexity::Standard);
    let record = launch_task_session(&ctx, &input)?;
    record_launch_quota(
        state.sqlite.as_ref(),
        &state.providers,
        &record.provider_id,
        complexity,
        record.status == SessionStatus::RateLimited,
    )?;
    Ok(record)
}

#[tauri::command]
pub fn cmd_list_sessions(
    state: State<'_, AppState>,
    project_id: Option<String>,
) -> Result<Vec<SessionRecord>, String> {
    list_sessions(state.sqlite.as_ref(), project_id.as_deref())
}

#[tauri::command]
pub fn cmd_read_session_logs(
    state: State<'_, AppState>,
    session_id: String,
    max_entries: Option<usize>,
) -> Result<Vec<SessionLogEntry>, String> {
    read_session_logs(state.logs.as_ref(), &session_id, max_entries.unwrap_or(100))
}

#[tauri::command]
pub fn cmd_tmux_capture_pane(tmux_session: String) -> Result<String, String> {
    capture_tmux_pane(&SystemProcessExecutor, &tmux_session)
}

#[tauri::command]
pub fn cmd_tmux_send_keys(tmux_session: String, input: String) -> Result<(), String> {
    send_tmux_keys(&SystemProcessExecutor, &tmux_session, &input)
}

#[tauri::command]
pub fn cmd_list_quotas(state: State<'_, AppState>) -> Result<Vec<QuotaState>, String> {
    list_provider_quotas(state.sqlite.as_ref(), &state.providers)
}

#[tauri::command]
pub fn cmd_set_provider_quota(
    state: State<'_, AppState>,
    provider_id: String,
    available_pct: u8,
) -> Result<QuotaState, String> {
    set_provider_quota(
        state.sqlite.as_ref(),
        &state.providers,
        &provider_id,
        available_pct,
    )
}

#[tauri::command]
pub fn cmd_failover_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<FailoverResult, String> {
    let live = state.live_providers();
    let ctx = state.session_context(&live);
    failover_session(&ctx, state.sqlite.as_ref(), &session_id)
}

#[tauri::command]
pub fn cmd_verify_session_gate(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<VerificationOutcome, String> {
    let outcome = verify_and_complete_session(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        state.gate_runner.as_ref(),
        &session_id,
    )?;
    if let Some(session) = SessionRepository::find_by_id(state.sqlite.as_ref(), &session_id)? {
        let complexity = TaskRepository::find_by_id(state.sqlite.as_ref(), &session.task_id)?
            .map(|t| t.complexity())
            .unwrap_or(TaskComplexity::Standard);
        let failure_reason = if outcome.task_closed {
            None
        } else {
            Some(outcome.evaluation.tail_output.clone())
        };
        let _ = record_session_telemetry(
            state.sqlite.as_ref(),
            &session,
            complexity,
            outcome.evaluation.verdict,
            failure_reason,
        );
    }
    Ok(outcome)
}

#[tauri::command]
pub fn cmd_run_autonomous_batch(
    state: State<'_, AppState>,
    request: BatchRunRequest,
) -> Result<BatchRunReport, String> {
    let live = state.live_providers();
    let ctx = state.session_context(&live);
    run_autonomous_batch(
        &ctx,
        state.sqlite.as_ref(),
        state.gate_runner.as_ref(),
        state.sqlite.as_ref(),
        state.notifier.as_ref(),
        &request,
    )
}

#[tauri::command]
pub fn cmd_get_telemetry_overview(state: State<'_, AppState>) -> Result<TelemetryOverview, String> {
    get_telemetry_overview(state.sqlite.as_ref())
}

#[tauri::command]
pub fn cmd_evaluate_proposals(
    state: State<'_, AppState>,
) -> Result<Vec<ImprovementProposal>, String> {
    evaluate_improvement_proposals(state.sqlite.as_ref())
}

#[tauri::command]
pub fn cmd_decide_proposal(
    state: State<'_, AppState>,
    proposal_id: String,
    approve: bool,
) -> Result<ImprovementProposal, String> {
    decide_proposal(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        &proposal_id,
        approve,
    )
}

#[tauri::command]
pub fn cmd_sync_project_skills(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<SkillSyncReport, String> {
    sync_project_skills(state.sqlite.as_ref(), state.skills.as_ref(), &project_id)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::domain::project::ProjectKind;
    use crate::domain::session::ExecutionMode;

    #[test]
    fn app_state_integrates_sqlite_importers_and_launch_preview() {
        let dir = std::env::temp_dir().join("kleiber-cmd-en-phase2");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let state = AppState::in_memory();
        register_project(
            state.sqlite.as_ref(),
            RegisterProjectCommand {
                id: "p-int".into(),
                name: "Integration".into(),
                relative_path: dir.to_str().unwrap().to_string(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Prioritized,
            },
            state.max_prioritized,
        )
        .unwrap();

        let json_path = dir.join("FEATURES.json");
        fs::write(&json_path, r#"{"tasks":[{"id":"f1","title":"From json"}]}"#).unwrap();
        let res_json = state
            .run_import(
                "p-int",
                json_path.to_str().unwrap(),
                ImportFormat::FeaturesJson,
            )
            .unwrap();
        assert_eq!(res_json.imported, 1);

        let md_path = dir.join("BOARD.md");
        fs::write(&md_path, "## To Do\n- [ ] From markdown\n").unwrap();
        let res_md = state
            .run_import(
                "p-int",
                md_path.to_str().unwrap(),
                ImportFormat::MarkdownKanban,
            )
            .unwrap();
        assert_eq!(res_md.imported, 1);

        let live = state.live_providers();
        let ctx = state.session_context(&live);
        let plan = prepare_task_launch(
            &ctx,
            &LaunchTaskInput {
                task_id: "p-int-f1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
            },
        )
        .unwrap();
        assert_eq!(plan.recommendation.provider_id, "claude-personal");
        assert!(plan.command_preview.contains("--strict-mcp-config"));

        set_provider_quota(state.sqlite.as_ref(), &state.providers, "antigravity", 25).unwrap();
        let updated_live = state.live_providers();
        assert_eq!(updated_live[0].available_quota_pct, 25);

        let synced =
            sync_project_skills(state.sqlite.as_ref(), state.skills.as_ref(), "p-int").unwrap();
        assert_eq!(synced.skills_synced, 4);
        assert_eq!(
            get_telemetry_overview(state.sqlite.as_ref())
                .unwrap()
                .total_runs,
            0
        );

        let cfg = LocalConfig {
            data_dir: dir.join("data").to_str().unwrap().to_string(),
            max_prioritized_projects: 2,
            ..LocalConfig::default()
        };
        let file_state = AppState::from_config(&cfg).unwrap();
        assert_eq!(file_state.max_prioritized, 2);

        let _ = fs::remove_dir_all(&dir);
    }
}
