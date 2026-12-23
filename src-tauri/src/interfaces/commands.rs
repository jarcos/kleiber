use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::UpdaterExt;

use crate::application::appearance::list_system_fonts;
use crate::application::attachments::{
    create_task_with_attachments, delete_task, pick_image_files, preview_image_sources,
    read_task_attachment_preview, remove_task_attachment, ImageSourcePreview,
};
use crate::application::conventions::{refresh_projects, RefreshReport};
use crate::application::god_mode::{
    answer_input_request_with_dispatch, god_mode_overview, plan_god_mode_tick,
    reconcile_interrupted_sessions, resolve_open_input_requests_for_task, run_god_mode_task,
    set_god_mode_enabled, set_project_god_mode_excluded, stop_all_god_mode,
    supervise_manual_sessions, suspend_manual_session, GodModeContext, GodModeOverview,
    GodModeTaskReport, ManualSupervisionAction, StopAllReport,
};
use crate::application::improvement::{
    decide_proposal, evaluate_improvement_proposals, get_telemetry_overview,
    record_session_telemetry, sync_project_skills, SkillSyncReport, TelemetryOverview,
};
use crate::application::kanban::{
    block_task, bootstrap_project_memory, export_project_kanban, import_tasks_from_source,
    list_tasks, migrate_project_handoffs, move_task, reorder_task, save_project_memory,
    unblock_task, ImportSummary, KanbanFilter,
};
use crate::application::lead::{
    append_subagent_event, failover_lead, read_lead_thread, save_lead_thread_markdown,
    send_lead_message, LeadFailoverResult, LeadMessageRequest, LeadTurnResponse,
    LeadUseCaseContext,
};
use crate::application::onboarding::{
    onboard_workspace_with_progress, pick_workspace_directory, OnboardingUseCaseContext,
};
use crate::application::orchestrator::{run_autonomous_batch, BatchRunReport, BatchRunRequest};
use crate::application::portfolio::{
    change_project_phase, list_projects, register_project, RegisterProjectCommand,
};
use crate::application::ports::{
    AttachmentStore, ClipboardWriter, ConventionsStore, DirectoryPicker, GateRunner,
    GitHostIdentity, ImagePicker, LeadThreadStore, ManualSessionController, MemoryStore, Notifier,
    ProviderReadinessProbe, QuotaProbe, RunnerResolver, SessionLivenessProbe, SessionLogStore,
    SessionRepository, SkillSyncStore, SystemClock, SystemFontCatalog, TaskCloser, TaskImporter,
    TaskRepository, TriageRunner, WorkspaceInspector, WorkspaceProvisioner, WorktreeManager,
};
use crate::application::quota::{
    failover_session, list_provider_quotas, profiles_with_live_quotas, record_launch_quota,
    set_provider_quota, sync_live_quotas, FailoverResult, HandoffSources,
};
use crate::application::readiness::{
    build_signin_spec, check_providers_readiness, SignInLaunchSpec,
};
use crate::application::sessions::{
    launch_task_session, prepare_task_launch, read_session_logs, reconcile_live_sessions,
    DetachedSessionEvent, DetachedSessionTracker, LaunchPlan, LaunchTaskInput,
    SessionUseCaseContext,
};
use crate::application::system_health::{
    get_health_summary, recommend_model_for_task, HealthSummary,
};
use crate::application::triage::{
    run_triage_turn, TriageSessionRequest, TriageSessionResponse, TriageUseCaseContext,
};
use crate::application::verification::{verify_and_complete_session, VerificationOutcome};
use crate::application::worktrees::{release_session_worktree, WorktreeRelease};
use crate::domain::appearance::{AppearanceSettings, FontFamily};
use crate::domain::gate::GateVerdict;
use crate::domain::god_mode::{
    clamp_max_concurrent, DeterministicDecisionEngine, GodModeSnapshot, GodModeState, InputRequest,
    LaunchDecision,
};
use crate::domain::layout::LayoutSettings;
use crate::domain::lead::LeadThread;
use crate::domain::mcp::{McpServerSpec, ZeroBloatMcpSelector};
use crate::domain::memory::MemoryDocument;
use crate::domain::onboarding::{OnboardingProgressEvent, OnboardingReport, OnboardingRequest};
use crate::domain::project::{Project, ProjectPhase};
use crate::domain::quota::QuotaState;
use crate::domain::readiness::{ProviderReadiness, UpdateInfo};
use crate::domain::routing::{ModelRecommendation, ProviderProfile, TaskComplexity};
use crate::domain::session::{
    validate_clipboard_write, InputPromptWatcher, SessionLogEntry, SessionRecord, SessionStatus,
};
use crate::domain::task::{KanbanStatus, NewTaskInput, Task};
use crate::domain::telemetry::ImprovementProposal;
use crate::infrastructure::agents::executor::SystemProcessExecutor;
use crate::infrastructure::agents::process_registry::{ProcessRegistry, TrackedProcessExecutor};
use crate::infrastructure::agents::pty::{
    PtyDataEvent, PtyExitEvent, PtyNeedsInputEvent, PtySessionManager,
};
use crate::infrastructure::agents::quota_probe::CliQuotaProbe;
use crate::infrastructure::agents::readiness_probe::CliReadinessProbe;
use crate::infrastructure::agents::registry::AgentRunnerRegistry;
use crate::infrastructure::agents::tmux::{
    capture_tmux_pane, kill_tmux_session, open_external_url, open_tmux_in_terminal,
    resize_tmux_window, send_tmux_keys, send_tmux_literal, send_tmux_special_key,
    TmuxLivenessProbe,
};
use crate::infrastructure::agents::triage_runner::CliTriageRunner;
use crate::infrastructure::attachments::fs_store::FsAttachmentStore;
use crate::infrastructure::attachments::image_picker::OsImagePicker;
use crate::infrastructure::clipboard::SystemClipboard;
use crate::infrastructure::config::{
    appearance_from_json, expand_user_path, layout_from_json, LocalConfig,
};
use crate::infrastructure::fonts::SystemFonts;
use crate::infrastructure::git::gate_runner::ShellGateRunner;
use crate::infrastructure::git::host_identity::GhCliIdentity;
use crate::infrastructure::git::state_reader::GitStateReader;
use crate::infrastructure::git::workspace_provisioner::{
    FsGitWorkspaceProvisioner, OsDirectoryPicker,
};
use crate::infrastructure::git::worktree_manager::GitWorktreeManager;
use crate::infrastructure::importers::features_json::FeaturesJsonImporter;
use crate::infrastructure::importers::markdown_kanban::MarkdownKanbanImporter;
use crate::infrastructure::logs::jsonl_store::JsonlSessionLogStore;
use crate::infrastructure::memory::conventions_store::{
    FsConventionsStore, KLEIBER_CONVENTIONS_TEMPLATE,
};
use crate::infrastructure::memory::fs_store::FsMemoryStore;
use crate::infrastructure::memory::inspector::FsWorkspaceInspector;
use crate::infrastructure::memory::lead_store::FsLeadThreadStore;
use crate::infrastructure::notifications::fanout::FanoutNotifier;
use crate::infrastructure::notifications::ntfy::NtfyNotifier;
use crate::infrastructure::persistence::sqlite::SqliteRepository;
use crate::infrastructure::skills::fs_sync::FsSkillSyncStore;

/// Event emitted whenever God Mode's status or queue changes.
pub const GOD_MODE_CHANGED_EVENT: &str = "god-mode-changed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportFormat {
    FeaturesJson,
    MarkdownKanban,
}

/// Test-only identity: no own owners and no `gh` process spawned.
#[cfg(test)]
struct NoGitHostIdentity;

#[cfg(test)]
impl GitHostIdentity for NoGitHostIdentity {
    fn own_owners(&self) -> Vec<String> {
        vec![]
    }
}

/// A moved task and any isolated worktree releases triggered by closing it.
#[derive(Debug, Serialize)]
pub struct MoveTaskOutcome {
    #[serde(flatten)]
    pub task: Task,
    pub worktree_releases: Vec<WorktreeRelease>,
}

/// Shared application state wired at Tauri's composition root.
pub struct AppState {
    pub sqlite: Arc<SqliteRepository>,
    pub memory: Arc<dyn MemoryStore>,
    pub lead_store: Arc<dyn LeadThreadStore>,
    pub inspector: Arc<dyn WorkspaceInspector>,
    pub provisioner: Arc<dyn WorkspaceProvisioner>,
    pub conventions: Arc<dyn ConventionsStore>,
    pub git_identity: Arc<dyn GitHostIdentity>,
    pub directory_picker: Arc<dyn DirectoryPicker>,
    pub image_picker: Arc<dyn ImagePicker>,
    pub attachments: Arc<dyn AttachmentStore>,
    pub logs: Arc<dyn SessionLogStore>,
    pub runners: Arc<dyn RunnerResolver>,
    pub triage_runner: Arc<dyn TriageRunner>,
    pub quota_probe: Arc<dyn QuotaProbe>,
    pub readiness_probe: Arc<dyn ProviderReadinessProbe>,
    pub liveness: Arc<dyn SessionLivenessProbe>,
    pub pty: Arc<PtySessionManager>,
    pub gate_runner: Arc<dyn GateRunner>,
    pub skills: Arc<dyn SkillSyncStore>,
    pub fonts: Arc<dyn SystemFontCatalog>,
    pub clipboard: Arc<dyn ClipboardWriter>,
    pub config: Mutex<LocalConfig>,
    pub config_path: PathBuf,
    pub worktrees: Arc<dyn WorktreeManager>,
    pub processes: Arc<ProcessRegistry>,
    /// In-memory God Mode scheduler: always `Off` when the app starts.
    pub god_mode: Mutex<GodModeState>,
    /// Desktop (macOS) notification channel, attached once the Tauri app is running.
    pub desktop_notifier: Mutex<Option<Arc<dyn Notifier>>>,
}

impl AppState {
    pub fn from_config(cfg: &LocalConfig) -> Result<Self, String> {
        let sqlite = Arc::new(SqliteRepository::open_file(&cfg.database_path())?);
        let logs = Arc::new(JsonlSessionLogStore::new(cfg.logs_dir()));
        let processes = Arc::new(ProcessRegistry::default());
        let runners = Arc::new(AgentRunnerRegistry::with_executor(
            cfg.ephemeral_mcp_dir(),
            Arc::new(TrackedProcessExecutor::new(processes.clone())),
        ));
        Ok(Self {
            sqlite,
            memory: Arc::new(FsMemoryStore::new(cfg.handoffs_dir())),
            lead_store: Arc::new(FsLeadThreadStore::new(cfg.projects_dir())),
            inspector: Arc::new(FsWorkspaceInspector::system()),
            provisioner: Arc::new(FsGitWorkspaceProvisioner::system()),
            conventions: Arc::new(FsConventionsStore),
            git_identity: Arc::new(GhCliIdentity::system()),
            directory_picker: Arc::new(OsDirectoryPicker::system()),
            image_picker: Arc::new(OsImagePicker::system()),
            attachments: Arc::new(FsAttachmentStore::new(cfg.attachments_dir())),
            logs,
            runners,
            triage_runner: Arc::new(CliTriageRunner::system(cfg.ephemeral_mcp_dir())),
            quota_probe: Arc::new(CliQuotaProbe::system()),
            readiness_probe: Arc::new(CliReadinessProbe::system()),
            liveness: Arc::new(TmuxLivenessProbe::system()),
            pty: Arc::new(PtySessionManager::new()),
            gate_runner: Arc::new(ShellGateRunner::system()),
            skills: Arc::new(FsSkillSyncStore),
            fonts: Arc::new(SystemFonts),
            clipboard: Arc::new(SystemClipboard),
            config: Mutex::new(cfg.clone()),
            config_path: LocalConfig::default_config_path(),
            worktrees: Arc::new(GitWorktreeManager::system(cfg.worktrees_dir())),
            processes,
            god_mode: Mutex::new(GodModeState::new(cfg.god_mode_max_concurrent)),
            desktop_notifier: Mutex::new(None),
        })
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        struct NoopClipboard;
        impl ClipboardWriter for NoopClipboard {
            fn write_text(&self, _text: &str) -> Result<(), String> {
                Ok(())
            }
        }
        let temp = std::env::temp_dir().join(format!("kleiber-state-test-{}", std::process::id()));
        let cfg = LocalConfig::default();
        Self {
            sqlite: Arc::new(SqliteRepository::in_memory().unwrap()),
            memory: Arc::new(FsMemoryStore::new(temp.join("handoffs"))),
            lead_store: Arc::new(FsLeadThreadStore::new(temp.join("projects"))),
            inspector: Arc::new(FsWorkspaceInspector::system()),
            provisioner: Arc::new(FsGitWorkspaceProvisioner::system()),
            conventions: Arc::new(FsConventionsStore),
            git_identity: Arc::new(NoGitHostIdentity),
            directory_picker: Arc::new(OsDirectoryPicker::system()),
            image_picker: Arc::new(OsImagePicker::system()),
            attachments: Arc::new(FsAttachmentStore::new(temp.join("attachments"))),
            logs: Arc::new(JsonlSessionLogStore::new(temp.join("logs"))),
            runners: Arc::new(AgentRunnerRegistry::with_reference_adapters(
                temp.join("mcp"),
            )),
            triage_runner: Arc::new(CliTriageRunner::system(temp.join("mcp"))),
            quota_probe: Arc::new(CliQuotaProbe::system()),
            readiness_probe: Arc::new(CliReadinessProbe::system()),
            liveness: Arc::new(TmuxLivenessProbe::system()),
            pty: Arc::new(PtySessionManager::new()),
            gate_runner: Arc::new(ShellGateRunner::system()),
            skills: Arc::new(FsSkillSyncStore),
            fonts: Arc::new(SystemFonts),
            clipboard: Arc::new(NoopClipboard),
            config: Mutex::new(cfg),
            config_path: temp.join("config.json"),
            worktrees: Arc::new(GitWorktreeManager::system(temp.join("worktrees"))),
            processes: Arc::new(ProcessRegistry::default()),
            god_mode: Mutex::new(GodModeState::default()),
            desktop_notifier: Mutex::new(None),
        }
    }

    pub fn current_config(&self) -> LocalConfig {
        self.config.lock().unwrap().clone()
    }

    pub fn update_settings(&self, mut next: LocalConfig) -> Result<LocalConfig, String> {
        next.max_prioritized_projects = next.max_prioritized_projects.clamp(1, 10);
        if next.providers.is_empty() {
            return Err("at least one AI provider must remain configured".to_string());
        }
        // Appearance, layout, God Mode limit, and the MCP catalog have their own commands;
        // a stale settings form must not revert them.
        let mut current = self.config.lock().unwrap();
        next.set_appearance(current.appearance());
        next.god_mode_max_concurrent = current.god_mode_max_concurrent;
        next.layout = current.layout;
        next.mcp_catalog = current.mcp_catalog.clone();
        next.save_to(&self.config_path)?;
        *current = next.clone();
        Ok(next)
    }

    /// Registers or updates one MCP server definition in `config.json` and returns the catalog.
    pub fn register_mcp_server(&self, spec: McpServerSpec) -> Result<Vec<McpServerSpec>, String> {
        let mut current = self.config.lock().unwrap();
        let next_catalog = ZeroBloatMcpSelector::upsert_server(&current.mcp_catalog, spec)
            .map_err(|e| e.to_string())?;
        let mut next = current.clone();
        next.mcp_catalog = next_catalog;
        next.save_to(&self.config_path)?;
        *current = next;
        Ok(current.mcp_catalog.clone())
    }

    /// Removes an MCP server definition by name from `config.json` and returns the catalog.
    pub fn remove_mcp_server(&self, name: &str) -> Result<Vec<McpServerSpec>, String> {
        let mut current = self.config.lock().unwrap();
        let next_catalog = ZeroBloatMcpSelector::remove_server(&current.mcp_catalog, name)
            .map_err(|e| e.to_string())?;
        let mut next = current.clone();
        next.mcp_catalog = next_catalog;
        next.save_to(&self.config_path)?;
        *current = next;
        Ok(current.mcp_catalog.clone())
    }

    /// Validates and persists the full MCP catalog to `config.json`.
    pub fn save_mcp_catalog(
        &self,
        catalog: Vec<McpServerSpec>,
    ) -> Result<Vec<McpServerSpec>, String> {
        let validated =
            ZeroBloatMcpSelector::validate_catalog(&catalog).map_err(|e| e.to_string())?;
        let mut current = self.config.lock().unwrap();
        let mut next = current.clone();
        next.mcp_catalog = validated;
        next.save_to(&self.config_path)?;
        *current = next;
        Ok(current.mcp_catalog.clone())
    }

    /// Validates, persists, and returns the appearance preferences.
    pub fn update_appearance(
        &self,
        appearance: &serde_json::Value,
    ) -> Result<AppearanceSettings, String> {
        let mut current = self.config.lock().unwrap();
        let mut next = current.clone();
        next.set_appearance(appearance_from_json(appearance));
        next.save_to(&self.config_path)?;
        *current = next;
        Ok(current.appearance())
    }

    /// Validates, persists, and returns the layout preferences.
    pub fn update_layout(&self, layout: &serde_json::Value) -> Result<LayoutSettings, String> {
        let mut current = self.config.lock().unwrap();
        let mut next = current.clone();
        next.set_layout(layout_from_json(layout));
        next.save_to(&self.config_path)?;
        *current = next;
        Ok(current.layout)
    }

    pub fn live_providers(&self, cfg: &LocalConfig) -> Vec<ProviderProfile> {
        profiles_with_live_quotas(self.sqlite.as_ref(), &cfg.providers)
            .unwrap_or_else(|_| cfg.providers.clone())
    }

    pub fn resolve_signin_spec(&self, provider_id: &str) -> Result<SignInLaunchSpec, String> {
        let cfg = self.current_config();
        let expanded_cfg_dir = cfg
            .provider_runtime
            .iter()
            .find(|r| r.provider_id == provider_id)
            .and_then(|r| r.config_dir.as_deref())
            .filter(|s| !s.trim().is_empty())
            .map(|d| expand_user_path(d).display().to_string());
        build_signin_spec(
            &cfg.providers,
            &cfg.provider_runtime,
            provider_id,
            expanded_cfg_dir,
        )
    }

    pub fn session_context<'a>(
        &'a self,
        cfg: &'a LocalConfig,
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
            runtime_settings: &cfg.provider_runtime,
            mcp_catalog: &cfg.mcp_catalog,
            rtk_enabled: cfg.use_rtk,
            worktrees: Some(self.worktrees.as_ref()),
            attachments: Some(self.attachments.as_ref()),
            permission_mode: cfg.terminal_permission_mode,
        }
    }

    pub fn create_task(&self, input: NewTaskInput, sources: &[String]) -> Result<Task, String> {
        create_task_with_attachments(
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            self.attachments.as_ref(),
            input,
            sources,
        )
    }

    pub fn delete_task(&self, task_id: &str) -> Result<(), String> {
        delete_task(
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            self.attachments.as_ref(),
            task_id,
        )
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

    pub fn recommend(
        &self,
        complexity: TaskComplexity,
        providers: Option<Vec<ProviderProfile>>,
    ) -> Result<ModelRecommendation, String> {
        let cfg = self.current_config();
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        let live = self.live_providers(&cfg);
        let pool = providers.as_deref().unwrap_or(&live);
        recommend_model_for_task(complexity, pool).map_err(|e| e.to_string())
    }

    pub fn register_project_with_memory(
        &self,
        command: RegisterProjectCommand,
    ) -> Result<Project, String> {
        let max = self.current_config().max_prioritized_projects;
        let project = register_project(self.sqlite.as_ref(), command, max)?;
        let _ = bootstrap_project_memory(
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            self.memory.as_ref(),
            self.inspector.as_ref(),
            project.id(),
            false,
        );
        Ok(project)
    }

    pub fn onboard_workspace_with_progress<F>(
        &self,
        request: OnboardingRequest,
        on_progress: F,
    ) -> Result<OnboardingReport, String>
    where
        F: FnMut(OnboardingProgressEvent),
    {
        let ctx = OnboardingUseCaseContext {
            projects: self.sqlite.as_ref(),
            memory: self.memory.as_ref(),
            inspector: self.inspector.as_ref(),
            provisioner: self.provisioner.as_ref(),
            conventions: self.conventions.as_ref(),
            identity: self.git_identity.as_ref(),
            conventions_template: KLEIBER_CONVENTIONS_TEMPLATE,
            max_prioritized: self.current_config().max_prioritized_projects,
        };
        onboard_workspace_with_progress(&ctx, request, on_progress)
    }

    pub fn pick_workspace_directory(&self) -> Result<Option<String>, String> {
        pick_workspace_directory(self.directory_picker.as_ref())
    }

    pub fn write_clipboard_text(&self, text: &str) -> Result<(), String> {
        let valid = validate_clipboard_write(text)?;
        self.clipboard.write_text(valid)
    }

    pub fn triage_turn(
        &self,
        request: &TriageSessionRequest,
    ) -> Result<TriageSessionResponse, String> {
        let cfg = self.current_config();
        let ctx = TriageUseCaseContext {
            projects: self.sqlite.as_ref(),
            tasks: self.sqlite.as_ref(),
            memory: self.memory.as_ref(),
            quotas: self.sqlite.as_ref(),
            triage_runner: self.triage_runner.as_ref(),
            attachments: self.attachments.as_ref(),
            providers: &cfg.providers,
            runtime_settings: &cfg.provider_runtime,
        };
        run_triage_turn(&ctx, request)
    }

    pub fn prepare_launch(&self, input: &LaunchTaskInput) -> Result<LaunchPlan, String> {
        let cfg = self.current_config();
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        let live = self.live_providers(&cfg);
        let ctx = self.session_context(&cfg, &live);
        prepare_task_launch(&ctx, input)
    }

    pub fn launch_session(&self, input: &LaunchTaskInput) -> Result<SessionRecord, String> {
        let cfg = self.current_config();
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        let live = self.live_providers(&cfg);
        let ctx = self.session_context(&cfg, &live);
        let complexity = TaskRepository::find_by_id(self.sqlite.as_ref(), &input.task_id)?
            .map(|t| t.complexity())
            .unwrap_or(TaskComplexity::Standard);
        let record = launch_task_session(&ctx, input)?;
        record_launch_quota(
            self.sqlite.as_ref(),
            &cfg.providers,
            &record.provider_id,
            complexity,
            record.status == SessionStatus::RateLimited,
        )?;
        Ok(record)
    }

    pub fn ensure_tmux_alive(&self, tmux_session: &str) -> Result<(), String> {
        if !self.liveness.is_tmux_session_alive(tmux_session) {
            let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
            return Err(
                "Previous tmux session is no longer active. Click Start Agent to open a fresh session."
                    .to_string(),
            );
        }
        Ok(())
    }

    pub fn failover(&self, session_id: &str) -> Result<FailoverResult, String> {
        let cfg = self.current_config();
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        let old_tmux = SessionRepository::find_by_id(self.sqlite.as_ref(), session_id)?
            .and_then(|s| s.tmux_session);
        let ctx = self.session_context(&cfg, &cfg.providers);
        let repository = GitStateReader::system();
        let sources = HandoffSources {
            liveness: self.liveness.as_ref(),
            repository: &repository,
        };
        let result = failover_session(&ctx, self.sqlite.as_ref(), &sources, session_id)?;
        if let Some(tmux) = old_tmux {
            if result.new_session.tmux_session.as_deref() != Some(tmux.as_str()) {
                self.pty.detach(&tmux);
                let _ = kill_tmux_session(&SystemProcessExecutor, &tmux);
            }
        }
        Ok(result)
    }

    pub fn poll_detached_events(
        &self,
        tracker: &mut DetachedSessionTracker,
    ) -> Result<Vec<DetachedSessionEvent>, String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        tracker.poll(
            self.sqlite.as_ref(),
            self.liveness.as_ref(),
            |tmux| self.pty.is_attached(tmux),
            now,
        )
    }

    pub fn close_task_live_sessions(&self, task_id: &str) -> Vec<WorktreeRelease> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Ok(all) = SessionRepository::list(self.sqlite.as_ref(), None) {
            for mut session in all {
                if session.task_id == task_id && session.status == SessionStatus::Running {
                    if let Some(tmux) = session.tmux_session.as_deref() {
                        self.pty.detach(tmux);
                        let _ = kill_tmux_session(&SystemProcessExecutor, tmux);
                    }
                    session.status = SessionStatus::Completed;
                    session.finished_at_unix = Some(now);
                    session.output_summary = "Task marked Done; live session closed.".to_string();
                    let _ = SessionRepository::save(self.sqlite.as_ref(), &session);
                }
            }
        }
        self.release_task_worktrees(task_id)
    }

    /// Best-effort release of every isolated worktree a closed task used (fast-forward or
    /// branch handoff; never discards uncommitted work).
    pub fn release_task_worktrees(&self, task_id: &str) -> Vec<WorktreeRelease> {
        let mut seen = std::collections::HashSet::new();
        let mut released = Vec::new();
        let sessions = SessionRepository::list(self.sqlite.as_ref(), None).unwrap_or_default();
        for session in sessions.iter().filter(|s| s.task_id == task_id) {
            let Some(path) = session.worktree_path.clone() else {
                continue;
            };
            if !seen.insert(path) {
                continue;
            }
            if let Ok(Some(release)) = release_session_worktree(
                self.sqlite.as_ref(),
                self.worktrees.as_ref(),
                session,
                true,
            ) {
                released.push(release);
            }
        }
        released
    }

    pub fn move_task_with_cleanup(
        &self,
        task_id: &str,
        next_status: KanbanStatus,
    ) -> Result<MoveTaskOutcome, String> {
        let task = move_task(self.sqlite.as_ref(), task_id, next_status)?;
        let worktree_releases = if next_status == KanbanStatus::Done {
            let released = self.close_task_live_sessions(task_id);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = resolve_open_input_requests_for_task(
                self.sqlite.as_ref(),
                task_id,
                "Task marked Done.",
                now,
            );
            let _ = append_subagent_event(
                self.lead_store.as_ref(),
                task.project_id(),
                task.id(),
                None,
                None,
                None,
                &format!(
                    "Task **{}** marked Done by hand; no gate was run.",
                    task.title()
                ),
                now,
            );
            released
        } else {
            vec![]
        };
        Ok(MoveTaskOutcome {
            task,
            worktree_releases,
        })
    }

    pub fn verify_gate(&self, session_id: &str) -> Result<VerificationOutcome, String> {
        let mut outcome = verify_and_complete_session(
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            self.memory.as_ref(),
            self.gate_runner.as_ref(),
            session_id,
        )?;
        if let Some(session) = SessionRepository::find_by_id(self.sqlite.as_ref(), session_id)? {
            if outcome.task_closed {
                if let Some(tmux) = session.tmux_session.as_deref() {
                    self.pty.detach(tmux);
                    let _ = kill_tmux_session(&SystemProcessExecutor, tmux);
                }
                outcome.worktree_releases = self.release_task_worktrees(&session.task_id);
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = resolve_open_input_requests_for_task(
                    self.sqlite.as_ref(),
                    &session.task_id,
                    if outcome.evaluation.verdict == GateVerdict::Passed {
                        "Verification gate passed; task closed."
                    } else {
                        "Task closed without a gate."
                    },
                    now,
                );
            }
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let task_title = TaskRepository::find_by_id(self.sqlite.as_ref(), &session.task_id)?
                .map(|t| t.title().to_string())
                .unwrap_or_else(|| session.task_id.clone());
            let gate_report = if outcome.task_closed {
                match outcome.evaluation.verdict {
                    GateVerdict::Passed => {
                        format!("Subagent **{task_title}** passed `.gate` and was marked Done.")
                    }
                    _ => format!(
                        "Subagent **{task_title}** was marked Done without verification: the project has no gate."
                    ),
                }
            } else {
                format!(
                    "Subagent **{}** ran `.gate` ({:?}): {}",
                    task_title,
                    outcome.evaluation.verdict,
                    outcome
                        .evaluation
                        .tail_output
                        .lines()
                        .last()
                        .unwrap_or("needs attention")
                )
            };
            let _ = append_subagent_event(
                self.lead_store.as_ref(),
                &session.project_id,
                &session.task_id,
                Some(&session.id),
                Some(&session.provider_name),
                Some(&session.model),
                &gate_report,
                now,
            );
            let complexity = TaskRepository::find_by_id(self.sqlite.as_ref(), &session.task_id)?
                .map(|t| t.complexity())
                .unwrap_or(TaskComplexity::Standard);
            let failure_reason = if outcome.task_closed {
                None
            } else {
                Some(outcome.evaluation.tail_output.clone())
            };
            let _ = record_session_telemetry(
                self.sqlite.as_ref(),
                &session,
                complexity,
                outcome.evaluation.verdict,
                failure_reason,
            );
        }
        Ok(outcome)
    }

    /// Attaches the macOS notification channel once the Tauri app is running.
    pub fn attach_desktop_notifier(&self, notifier: Arc<dyn Notifier>) {
        *self.desktop_notifier.lock().unwrap() = Some(notifier);
    }

    fn with_god_mode<T>(
        &self,
        run: impl FnOnce(&GodModeContext<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        struct AppManualSessionController<'a> {
            liveness: &'a dyn SessionLivenessProbe,
            pty: &'a PtySessionManager,
        }
        impl ManualSessionController for AppManualSessionController<'_> {
            fn capture_pane(&self, tmux_session: &str) -> Result<String, String> {
                self.liveness.capture_tmux_pane(tmux_session)
            }
            fn send_input(&self, tmux_session: &str, input: &str) -> Result<(), String> {
                send_tmux_keys(&SystemProcessExecutor, tmux_session, input)
            }
            fn close_session(&self, tmux_session: &str) -> Result<(), String> {
                self.pty.detach(tmux_session);
                kill_tmux_session(&SystemProcessExecutor, tmux_session)
            }
        }

        let cfg = self.current_config();
        let ntfy = NtfyNotifier::system(cfg.ntfy_server.clone(), cfg.ntfy_topic.clone());
        let desktop = self.desktop_notifier.lock().unwrap().clone();
        let mut channels: Vec<&dyn Notifier> = vec![&ntfy];
        if let Some(desktop) = desktop.as_deref() {
            channels.push(desktop);
        }
        let notifier = FanoutNotifier::new(channels);
        let manual = AppManualSessionController {
            liveness: self.liveness.as_ref(),
            pty: &self.pty,
        };
        let ctx = GodModeContext {
            session: self.session_context(&cfg, &cfg.providers),
            quotas: self.sqlite.as_ref(),
            gate_runner: self.gate_runner.as_ref(),
            telemetry: self.sqlite.as_ref(),
            notifier: &notifier,
            settings: self.sqlite.as_ref(),
            inputs: self.sqlite.as_ref(),
            terminator: self.processes.as_ref(),
            manual: &manual,
            engine: &DeterministicDecisionEngine,
            clock: &SystemClock,
        };
        run(&ctx)
    }

    /// Closes autonomous sessions orphaned by a previous app run (God Mode itself stays off).
    pub fn reconcile_on_startup(&self) -> Result<Vec<String>, String> {
        let interrupted = reconcile_interrupted_sessions(
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            self.logs.as_ref(),
            &SystemClock,
        )?;
        // Unknown session states must never cost a live terminal its MCP config.
        if let Ok(sessions) =
            reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None)
        {
            let live = sessions
                .into_iter()
                .filter(|s| s.status == SessionStatus::Running)
                .map(|s| s.id)
                .collect();
            self.runners.prune_finished_sessions(&live);
        }
        Ok(interrupted)
    }

    pub fn god_mode_is_enabled(&self) -> bool {
        self.god_mode
            .lock()
            .map(|g| g.is_enabled())
            .unwrap_or(false)
    }

    pub fn god_mode_snapshot(&self) -> Result<GodModeSnapshot, String> {
        self.god_mode
            .lock()
            .map(|g| g.snapshot())
            .map_err(|_| "God Mode state lock is poisoned".to_string())
    }

    pub fn god_mode_overview(&self) -> Result<GodModeOverview, String> {
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        self.with_god_mode(|ctx| god_mode_overview(ctx, &self.god_mode))
    }

    pub fn set_god_mode_enabled(&self, enabled: bool) -> Result<GodModeSnapshot, String> {
        self.with_god_mode(|ctx| set_god_mode_enabled(ctx, &self.god_mode, enabled))
    }

    /// Updates and persists the global session limit.
    pub fn set_god_mode_limit(&self, limit: usize) -> Result<GodModeSnapshot, String> {
        let clamped = clamp_max_concurrent(limit);
        {
            let mut current = self.config.lock().unwrap();
            let mut next = current.clone();
            next.god_mode_max_concurrent = clamped;
            next.save_to(&self.config_path)?;
            *current = next;
        }
        let mut state = self
            .god_mode
            .lock()
            .map_err(|_| "God Mode state lock is poisoned".to_string())?;
        state.set_max_concurrent(clamped);
        Ok(state.snapshot())
    }

    /// One scheduler tick; returns the launches the runtime must dispatch.
    pub fn god_mode_tick(&self) -> Result<Vec<LaunchDecision>, String> {
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        self.with_god_mode(|ctx| plan_god_mode_tick(ctx, &self.god_mode))
    }

    /// Supervises live manual (`Conductor` / `tmux`) sessions while God Mode is enabled.
    pub fn god_mode_supervise_manual(&self) -> Result<Vec<ManualSupervisionAction>, String> {
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        self.with_god_mode(|ctx| supervise_manual_sessions(ctx, &self.god_mode))
    }

    /// Suspends a live manual (`Conductor`) session cleanly while keeping its task open for Resume.
    pub fn god_mode_suspend_session(&self, session_id: &str) -> Result<SessionRecord, String> {
        self.with_god_mode(|ctx| suspend_manual_session(ctx, &self.god_mode, session_id))
    }

    /// Runs one dispatched God Mode task to completion (blocking; call from a worker thread).
    pub fn god_mode_run(&self, launch: &LaunchDecision) -> Result<GodModeTaskReport, String> {
        self.with_god_mode(|ctx| run_god_mode_task(ctx, &self.god_mode, launch))
    }

    pub fn god_mode_stop_all(&self) -> Result<StopAllReport, String> {
        self.with_god_mode(|ctx| stop_all_god_mode(ctx, &self.god_mode))
    }

    pub fn answer_input(&self, request_id: &str, answer: &str) -> Result<InputRequest, String> {
        self.with_god_mode(|ctx| {
            answer_input_request_with_dispatch(ctx, &self.god_mode, request_id, answer)
        })
    }

    pub fn set_project_god_mode_excluded(
        &self,
        project_id: &str,
        excluded: bool,
    ) -> Result<Vec<String>, String> {
        self.with_god_mode(|ctx| set_project_god_mode_excluded(ctx, project_id, excluded))
    }

    fn with_lead<T>(
        &self,
        run: impl FnOnce(&LeadUseCaseContext<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        struct LeadManualBridge<'a> {
            liveness: &'a dyn SessionLivenessProbe,
            pty: &'a PtySessionManager,
        }
        impl ManualSessionController for LeadManualBridge<'_> {
            fn capture_pane(&self, tmux_session: &str) -> Result<String, String> {
                self.liveness.capture_tmux_pane(tmux_session)
            }
            fn send_input(&self, tmux_session: &str, input: &str) -> Result<(), String> {
                send_tmux_keys(&SystemProcessExecutor, tmux_session, input)
            }
            fn close_session(&self, tmux_session: &str) -> Result<(), String> {
                self.pty.detach(tmux_session);
                kill_tmux_session(&SystemProcessExecutor, tmux_session)
            }
        }
        struct LeadTaskCloser<'a>(&'a AppState);
        impl TaskCloser for LeadTaskCloser<'_> {
            fn close_task(&self, task_id: &str) -> Result<Vec<WorktreeRelease>, String> {
                self.0
                    .move_task_with_cleanup(task_id, KanbanStatus::Done)
                    .map(|outcome| outcome.worktree_releases)
            }
        }
        let cfg = self.current_config();
        let manual = LeadManualBridge {
            liveness: self.liveness.as_ref(),
            pty: &self.pty,
        };
        let ctx = LeadUseCaseContext {
            session: self.session_context(&cfg, &cfg.providers),
            quotas: self.sqlite.as_ref(),
            triage_runner: self.triage_runner.as_ref(),
            lead_store: self.lead_store.as_ref(),
            manual: &manual,
            attachments: self.attachments.as_ref(),
            clock: &SystemClock,
            closer: &LeadTaskCloser(self),
        };
        run(&ctx)
    }

    pub fn read_lead_thread(&self, project_id: &str) -> Result<LeadThread, String> {
        read_lead_thread(self.lead_store.as_ref(), project_id)
    }

    pub fn save_lead_thread(&self, project_id: &str, markdown: &str) -> Result<LeadThread, String> {
        save_lead_thread_markdown(self.lead_store.as_ref(), project_id, markdown)
    }

    pub fn send_lead_message(
        &self,
        request: &LeadMessageRequest,
    ) -> Result<LeadTurnResponse, String> {
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        self.with_lead(|ctx| send_lead_message(ctx, request))
    }

    pub fn failover_lead(
        &self,
        project_id: &str,
        target_provider_id: Option<&str>,
    ) -> Result<LeadFailoverResult, String> {
        self.with_lead(|ctx| failover_lead(ctx, project_id, target_provider_id))
    }

    pub fn report_subagent_to_lead(
        &self,
        project_id: &str,
        task_id: &str,
        session_id: Option<&str>,
        message: &str,
    ) -> Result<LeadThread, String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let session = match session_id {
            Some(id) => SessionRepository::find_by_id(self.sqlite.as_ref(), id)?,
            None => None,
        };
        append_subagent_event(
            self.lead_store.as_ref(),
            project_id,
            task_id,
            session_id,
            session.as_ref().map(|s| s.provider_name.as_str()),
            session.as_ref().map(|s| s.model.as_str()),
            message,
            now,
        )
    }

    pub fn run_batch(&self, request: &BatchRunRequest) -> Result<BatchRunReport, String> {
        let cfg = self.current_config();
        let _ = reconcile_live_sessions(self.sqlite.as_ref(), self.liveness.as_ref(), None);
        let live = self.live_providers(&cfg);
        let ctx = self.session_context(&cfg, &live);
        let notifier = NtfyNotifier::system(cfg.ntfy_server.clone(), cfg.ntfy_topic.clone());
        run_autonomous_batch(
            &ctx,
            self.sqlite.as_ref(),
            self.gate_runner.as_ref(),
            self.sqlite.as_ref(),
            &notifier,
            request,
        )
    }
}

#[tauri::command]
pub fn get_health(state: State<'_, AppState>) -> HealthSummary {
    let cfg = state.current_config();
    get_health_summary(state.live_providers(&cfg))
}

#[tauri::command]
pub fn recommend_routing(
    state: State<'_, AppState>,
    complexity: TaskComplexity,
    providers: Option<Vec<ProviderProfile>>,
) -> Result<ModelRecommendation, String> {
    state.recommend(complexity, providers)
}

#[tauri::command]
pub fn cmd_list_projects(state: State<'_, AppState>) -> Result<Vec<Project>, String> {
    list_projects(state.sqlite.as_ref())
}

#[tauri::command]
pub fn cmd_preview_conventions(state: State<'_, AppState>) -> Result<Vec<RefreshReport>, String> {
    let projects = list_projects(state.sqlite.as_ref())?;
    Ok(refresh_projects(
        &projects,
        state.conventions.as_ref(),
        KLEIBER_CONVENTIONS_TEMPLATE,
        None,
    ))
}

#[tauri::command]
pub fn cmd_refresh_conventions(
    state: State<'_, AppState>,
    project_ids: Vec<String>,
) -> Result<Vec<RefreshReport>, String> {
    let projects = list_projects(state.sqlite.as_ref())?;
    Ok(refresh_projects(
        &projects,
        state.conventions.as_ref(),
        KLEIBER_CONVENTIONS_TEMPLATE,
        Some(&project_ids),
    ))
}

#[tauri::command]
pub fn cmd_register_project(
    state: State<'_, AppState>,
    command: RegisterProjectCommand,
) -> Result<Project, String> {
    state.register_project_with_memory(command)
}

#[tauri::command]
pub async fn cmd_onboard_workspace(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    request: OnboardingRequest,
) -> Result<OnboardingReport, String> {
    let sqlite = state.sqlite.clone();
    let memory = state.memory.clone();
    let inspector = state.inspector.clone();
    let provisioner = state.provisioner.clone();
    let conventions = state.conventions.clone();
    let git_identity = state.git_identity.clone();
    let max_prioritized = state.current_config().max_prioritized_projects;

    tauri::async_runtime::spawn_blocking(move || {
        let ctx = OnboardingUseCaseContext {
            projects: sqlite.as_ref(),
            memory: memory.as_ref(),
            inspector: inspector.as_ref(),
            provisioner: provisioner.as_ref(),
            conventions: conventions.as_ref(),
            identity: git_identity.as_ref(),
            conventions_template: KLEIBER_CONVENTIONS_TEMPLATE,
            max_prioritized,
        };
        onboard_workspace_with_progress(&ctx, request, |event| {
            let _ = app.emit("onboarding-progress", &event);
        })
    })
    .await
    .map_err(|e| format!("onboarding task interrupted: {e}"))?
}

#[tauri::command]
pub async fn cmd_pick_workspace_directory(
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let picker = state.directory_picker.clone();
    tauri::async_runtime::spawn_blocking(move || pick_workspace_directory(picker.as_ref()))
        .await
        .map_err(|e| format!("directory picker interrupted: {e}"))?
}

#[tauri::command]
pub fn cmd_change_project_phase(
    state: State<'_, AppState>,
    project_id: String,
    next_phase: ProjectPhase,
) -> Result<Project, String> {
    let max = state.current_config().max_prioritized_projects;
    change_project_phase(state.sqlite.as_ref(), &project_id, next_phase, max)
}

#[tauri::command]
pub fn cmd_list_tasks(
    state: State<'_, AppState>,
    filter: KanbanFilter,
) -> Result<Vec<Task>, String> {
    list_tasks(state.sqlite.as_ref(), state.sqlite.as_ref(), &filter)
}

#[tauri::command]
pub fn cmd_create_task(
    state: State<'_, AppState>,
    input: NewTaskInput,
    attachment_paths: Option<Vec<String>>,
) -> Result<Task, String> {
    state.create_task(input, &attachment_paths.unwrap_or_default())
}

#[tauri::command]
pub fn cmd_reorder_tasks(
    state: State<'_, AppState>,
    task_id: String,
    to_index: usize,
) -> Result<(), String> {
    reorder_task(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        &task_id,
        to_index,
    )
}

#[tauri::command]
pub fn cmd_delete_task(state: State<'_, AppState>, task_id: String) -> Result<(), String> {
    state.delete_task(&task_id)
}

#[tauri::command]
pub fn cmd_remove_task_attachment(
    state: State<'_, AppState>,
    task_id: String,
    stored_path: String,
) -> Result<Task, String> {
    remove_task_attachment(
        state.sqlite.as_ref(),
        state.attachments.as_ref(),
        &task_id,
        &stored_path,
    )
}

#[tauri::command]
pub fn cmd_preview_image_sources(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Vec<ImageSourcePreview> {
    preview_image_sources(state.attachments.as_ref(), &paths)
}

#[tauri::command]
pub fn cmd_task_attachment_preview(
    state: State<'_, AppState>,
    task_id: String,
    stored_path: String,
) -> Result<String, String> {
    read_task_attachment_preview(
        state.sqlite.as_ref(),
        state.attachments.as_ref(),
        &task_id,
        &stored_path,
    )
}

#[tauri::command]
pub async fn cmd_pick_image_files(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let picker = state.image_picker.clone();
    tauri::async_runtime::spawn_blocking(move || pick_image_files(picker.as_ref()))
        .await
        .map_err(|e| format!("image picker interrupted: {e}"))?
}

#[tauri::command]
pub async fn cmd_triage_task_turn(
    state: State<'_, AppState>,
    request: TriageSessionRequest,
) -> Result<TriageSessionResponse, String> {
    state.triage_turn(&request)
}

#[tauri::command]
pub fn cmd_move_task(
    state: State<'_, AppState>,
    task_id: String,
    next_status: KanbanStatus,
) -> Result<MoveTaskOutcome, String> {
    state.move_task_with_cleanup(&task_id, next_status)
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
    state.prepare_launch(&input)
}

#[tauri::command]
pub async fn cmd_launch_task_session(
    state: State<'_, AppState>,
    input: LaunchTaskInput,
) -> Result<SessionRecord, String> {
    state.launch_session(&input)
}

#[tauri::command]
pub async fn cmd_list_sessions(
    state: State<'_, AppState>,
    project_id: Option<String>,
) -> Result<Vec<SessionRecord>, String> {
    reconcile_live_sessions(
        state.sqlite.as_ref(),
        state.liveness.as_ref(),
        project_id.as_deref(),
    )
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
pub async fn cmd_tmux_capture_pane(tmux_session: String) -> Result<String, String> {
    capture_tmux_pane(&SystemProcessExecutor, &tmux_session)
}

#[tauri::command]
pub async fn cmd_tmux_send_keys(tmux_session: String, input: String) -> Result<(), String> {
    send_tmux_keys(&SystemProcessExecutor, &tmux_session, &input)
}

#[tauri::command]
pub async fn cmd_tmux_send_literal(tmux_session: String, text: String) -> Result<(), String> {
    send_tmux_literal(&SystemProcessExecutor, &tmux_session, &text)
}

#[tauri::command]
pub async fn cmd_tmux_send_special_key(tmux_session: String, key: String) -> Result<(), String> {
    send_tmux_special_key(&SystemProcessExecutor, &tmux_session, &key)
}

#[tauri::command]
pub async fn cmd_tmux_resize(tmux_session: String, cols: u16, rows: u16) -> Result<(), String> {
    resize_tmux_window(&SystemProcessExecutor, &tmux_session, cols, rows)
}

type PtyDataCallback = Arc<dyn Fn(String) + Send + Sync>;
type PtyExitCallback = Arc<dyn Fn() + Send + Sync>;

fn make_pty_callbacks(
    app: tauri::AppHandle,
    session: String,
) -> (PtyDataCallback, PtyExitCallback) {
    let (app_data, sess_data) = (app.clone(), session.clone());
    let watcher = Arc::new(Mutex::new(InputPromptWatcher::new(20)));
    let on_data: PtyDataCallback = Arc::new(move |data| {
        let _ = app_data.emit(
            "pty-data",
            PtyDataEvent {
                session: sess_data.clone(),
                data: data.clone(),
            },
        );
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Some(reason) = watcher.lock().unwrap().observe(&data, now) {
            let reason_str = reason.to_string();
            let _ = app_data.emit(
                "pty-needs-input",
                PtyNeedsInputEvent {
                    session: sess_data.clone(),
                    reason: reason_str.clone(),
                },
            );
            let _ = app_data
                .notification()
                .builder()
                .title("Kleiber")
                .body(&reason_str)
                .show();
        }
    });
    let on_exit: PtyExitCallback = Arc::new(move || {
        let _ = app.emit(
            "pty-exit",
            PtyExitEvent {
                session: session.clone(),
            },
        );
    });
    (on_data, on_exit)
}

#[tauri::command]
pub async fn cmd_pty_attach(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    tmux_session: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state.ensure_tmux_alive(&tmux_session)?;
    let (on_data, on_exit) = make_pty_callbacks(app, tmux_session.clone());
    state
        .pty
        .attach_tmux(&tmux_session, cols, rows, on_data, on_exit)
}

#[tauri::command]
pub async fn cmd_pty_write(
    state: State<'_, AppState>,
    tmux_session: String,
    data: String,
) -> Result<(), String> {
    state.pty.write(&tmux_session, &data)
}

#[tauri::command]
pub async fn cmd_pty_resize(
    state: State<'_, AppState>,
    tmux_session: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state.pty.resize(&tmux_session, cols, rows)
}

#[tauri::command]
pub async fn cmd_pty_detach(
    state: State<'_, AppState>,
    tmux_session: String,
) -> Result<(), String> {
    state.pty.detach(&tmux_session);
    Ok(())
}

#[tauri::command]
pub async fn cmd_check_providers_readiness(
    state: State<'_, AppState>,
) -> Result<Vec<ProviderReadiness>, String> {
    let cfg = state.current_config();
    Ok(check_providers_readiness(
        state.readiness_probe.as_ref(),
        &cfg.providers,
        &cfg.provider_runtime,
    ))
}

#[tauri::command]
pub async fn cmd_pty_attach_signin(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
    cols: u16,
    rows: u16,
) -> Result<String, String> {
    let spec = state.resolve_signin_spec(&provider_id)?;
    let session_key = format!("signin-{provider_id}");
    let (on_data, on_exit) = make_pty_callbacks(app, session_key.clone());
    state.pty.attach_command_with_env(
        &session_key,
        &spec.program,
        &spec.args,
        &spec.env,
        cols,
        rows,
        on_data,
        on_exit,
    )?;
    Ok(session_key)
}

#[tauri::command]
pub async fn cmd_open_external_url(url: String) -> Result<(), String> {
    open_external_url(&SystemProcessExecutor, &url)
}

#[tauri::command]
pub fn cmd_write_clipboard_text(state: State<'_, AppState>, text: String) -> Result<(), String> {
    state.write_clipboard_text(&text)
}

#[tauri::command]
pub async fn cmd_check_update(app: tauri::AppHandle) -> Result<UpdateInfo, String> {
    let updater = app
        .updater()
        .map_err(|e| format!("updater unavailable: {e}"))?;
    match updater
        .check()
        .await
        .map_err(|e| format!("update check failed: {e}"))?
    {
        Some(update) => Ok(UpdateInfo::available(
            env!("CARGO_PKG_VERSION"),
            update.version,
            update.body,
        )),
        None => Ok(UpdateInfo::up_to_date(env!("CARGO_PKG_VERSION"))),
    }
}

#[tauri::command]
pub async fn cmd_install_update(app: tauri::AppHandle) -> Result<bool, String> {
    let updater = app
        .updater()
        .map_err(|e| format!("updater unavailable: {e}"))?;
    let Some(update) = updater
        .check()
        .await
        .map_err(|e| format!("update check failed: {e}"))?
    else {
        return Ok(false);
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("failed to install update: {e}"))?;
    app.restart();
}

#[tauri::command]
pub async fn cmd_tmux_open_in_terminal(
    state: State<'_, AppState>,
    tmux_session: String,
) -> Result<(), String> {
    let preferred = state.current_config().preferred_terminal;
    open_tmux_in_terminal(&SystemProcessExecutor, &tmux_session, preferred)
}

#[tauri::command]
pub fn cmd_get_settings(state: State<'_, AppState>) -> LocalConfig {
    state.current_config()
}

#[tauri::command]
pub fn cmd_save_settings(
    state: State<'_, AppState>,
    settings: LocalConfig,
) -> Result<LocalConfig, String> {
    state.update_settings(settings)
}

#[tauri::command]
pub fn cmd_get_mcp_catalog(state: State<'_, AppState>) -> Vec<McpServerSpec> {
    state.current_config().mcp_catalog
}

#[tauri::command]
pub fn cmd_register_mcp_server(
    state: State<'_, AppState>,
    server: McpServerSpec,
) -> Result<Vec<McpServerSpec>, String> {
    state.register_mcp_server(server)
}

#[tauri::command]
pub fn cmd_remove_mcp_server(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<McpServerSpec>, String> {
    state.remove_mcp_server(&name)
}

#[tauri::command]
pub fn cmd_save_mcp_catalog(
    state: State<'_, AppState>,
    catalog: Vec<McpServerSpec>,
) -> Result<Vec<McpServerSpec>, String> {
    state.save_mcp_catalog(catalog)
}

#[tauri::command]
pub fn cmd_get_appearance(state: State<'_, AppState>) -> AppearanceSettings {
    state.current_config().appearance()
}

#[tauri::command]
pub fn cmd_save_appearance(
    state: State<'_, AppState>,
    appearance: serde_json::Value,
) -> Result<AppearanceSettings, String> {
    state.update_appearance(&appearance)
}

#[tauri::command]
pub fn cmd_get_layout(state: State<'_, AppState>) -> LayoutSettings {
    state.current_config().layout
}

#[tauri::command]
pub fn cmd_save_layout(
    state: State<'_, AppState>,
    layout: serde_json::Value,
) -> Result<LayoutSettings, String> {
    state.update_layout(&layout)
}

#[tauri::command]
pub async fn cmd_list_system_fonts(state: State<'_, AppState>) -> Result<Vec<FontFamily>, String> {
    list_system_fonts(state.fonts.as_ref())
}

#[tauri::command]
pub fn cmd_list_quotas(state: State<'_, AppState>) -> Result<Vec<QuotaState>, String> {
    let cfg = state.current_config();
    list_provider_quotas(state.sqlite.as_ref(), &cfg.providers)
}

#[tauri::command]
pub async fn cmd_sync_live_quotas(state: State<'_, AppState>) -> Result<Vec<QuotaState>, String> {
    let cfg = state.current_config();
    sync_live_quotas(
        state.sqlite.as_ref(),
        state.quota_probe.as_ref(),
        &cfg.providers,
        &cfg.provider_runtime,
    )
}

#[tauri::command]
pub fn cmd_set_provider_quota(
    state: State<'_, AppState>,
    provider_id: String,
    available_pct: u8,
    weekly_pct: Option<u8>,
) -> Result<QuotaState, String> {
    let cfg = state.current_config();
    set_provider_quota(
        state.sqlite.as_ref(),
        &cfg.providers,
        &provider_id,
        available_pct,
        weekly_pct,
    )
}

#[tauri::command]
pub async fn cmd_failover_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<FailoverResult, String> {
    state.failover(&session_id)
}

#[tauri::command]
pub async fn cmd_verify_session_gate(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<VerificationOutcome, String> {
    state.verify_gate(&session_id)
}

#[tauri::command]
pub async fn cmd_run_autonomous_batch(
    state: State<'_, AppState>,
    request: BatchRunRequest,
) -> Result<BatchRunReport, String> {
    state.run_batch(&request)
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
pub fn cmd_migrate_project_handoffs(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<usize, String> {
    migrate_project_handoffs(state.sqlite.as_ref(), state.memory.as_ref(), &project_id)
}

#[tauri::command]
pub fn cmd_sync_project_skills(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<SkillSyncReport, String> {
    sync_project_skills(state.sqlite.as_ref(), state.skills.as_ref(), &project_id)
}

#[tauri::command]
pub async fn cmd_god_mode_overview(state: State<'_, AppState>) -> Result<GodModeOverview, String> {
    state.god_mode_overview()
}

#[tauri::command]
pub fn cmd_set_god_mode_enabled(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<GodModeSnapshot, String> {
    let snapshot = state.set_god_mode_enabled(enabled)?;
    let _ = app.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn cmd_set_god_mode_limit(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    limit: usize,
) -> Result<GodModeSnapshot, String> {
    let snapshot = state.set_god_mode_limit(limit)?;
    let _ = app.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn cmd_god_mode_stop_all(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<StopAllReport, String> {
    let report = state.god_mode_stop_all()?;
    if let Ok(snapshot) = state.god_mode_snapshot() {
        let _ = app.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
    }
    Ok(report)
}

#[tauri::command]
pub fn cmd_answer_input_request(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    answer: String,
) -> Result<InputRequest, String> {
    let request = state.answer_input(&request_id, &answer)?;
    if let Ok(snapshot) = state.god_mode_snapshot() {
        let _ = app.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
    }
    Ok(request)
}

#[tauri::command]
pub async fn cmd_god_mode_suspend_session(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<SessionRecord, String> {
    let session = state.god_mode_suspend_session(&session_id)?;
    if let Ok(snapshot) = state.god_mode_snapshot() {
        let _ = app.emit(GOD_MODE_CHANGED_EVENT, &snapshot);
    }
    Ok(session)
}

#[tauri::command]
pub fn cmd_set_project_god_mode_excluded(
    state: State<'_, AppState>,
    project_id: String,
    excluded: bool,
) -> Result<Vec<String>, String> {
    state.set_project_god_mode_excluded(&project_id, excluded)
}

#[tauri::command]
pub fn cmd_read_lead_thread(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<LeadThread, String> {
    state.read_lead_thread(&project_id)
}

#[tauri::command]
pub fn cmd_save_lead_thread(
    state: State<'_, AppState>,
    project_id: String,
    markdown: String,
) -> Result<LeadThread, String> {
    state.save_lead_thread(&project_id, &markdown)
}

#[tauri::command]
pub async fn cmd_send_lead_message(
    state: State<'_, AppState>,
    request: LeadMessageRequest,
) -> Result<LeadTurnResponse, String> {
    state.send_lead_message(&request)
}

#[tauri::command]
pub async fn cmd_failover_lead(
    state: State<'_, AppState>,
    project_id: String,
    target_provider_id: Option<String>,
) -> Result<LeadFailoverResult, String> {
    state.failover_lead(&project_id, target_provider_id.as_deref())
}

#[tauri::command]
pub fn cmd_report_subagent_to_lead(
    state: State<'_, AppState>,
    project_id: String,
    task_id: String,
    session_id: Option<String>,
    message: String,
) -> Result<LeadThread, String> {
    state.report_subagent_to_lead(&project_id, &task_id, session_id.as_deref(), &message)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::application::kanban::create_task;
    use crate::domain::project::ProjectKind;
    use crate::domain::routing::ProviderKind;
    use crate::domain::session::ExecutionMode;

    #[test]
    fn manual_review_bugs_import_once_with_reproduction_details() {
        let state = AppState::in_memory();
        register_project(
            state.sqlite.as_ref(),
            RegisterProjectCommand {
                id: "review".into(),
                name: "Review".into(),
                relative_path: "~/Projects/review".into(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Queue,
            },
            state.current_config().max_prioritized_projects,
        )
        .unwrap();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/review-bugs.json");
        let import = || {
            state
                .run_import("review", path, ImportFormat::FeaturesJson)
                .unwrap()
        };
        let first = import();
        assert!(first.imported > 0);
        assert_eq!(first.skipped_duplicates, 0);
        let second = import();
        assert_eq!(second.imported, 0);
        assert_eq!(second.skipped_duplicates, first.imported);
        let tasks = state.sqlite.list_by_project("review").unwrap();
        assert_eq!(tasks.len(), first.imported);
        for task in tasks {
            assert!(task.external_code().is_some());
            assert_eq!(task.status(), KanbanStatus::Todo);
            assert!(task.description().contains("Reproduce"));
            assert!(task.description().contains("Expected"));
            assert!(task.description().contains("Actual"));
            assert_eq!(task.verification_command(), Some("sh .gate"));
        }
    }

    #[test]
    fn app_state_integrates_sqlite_importers_and_launch_preview() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-cmd-en-phase2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let state = AppState::in_memory();
        let initial_cfg = state.current_config();
        register_project(
            state.sqlite.as_ref(),
            RegisterProjectCommand {
                id: "p-int".into(),
                name: "Integration".into(),
                relative_path: dir.to_str().unwrap().to_string(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Prioritized,
            },
            initial_cfg.max_prioritized_projects,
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

        let live = state.live_providers(&initial_cfg);
        let ctx = state.session_context(&initial_cfg, &live);
        let plan = prepare_task_launch(
            &ctx,
            &LaunchTaskInput {
                task_id: "p-int-f1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
                initial_message: None,
                resume: false,
            },
        )
        .unwrap();
        assert_eq!(plan.recommendation.provider_id, "claude-personal");
        assert!(plan.command_preview.contains("--strict-mcp-config"));

        set_provider_quota(
            state.sqlite.as_ref(),
            &initial_cfg.providers,
            "antigravity",
            25,
            Some(80),
        )
        .unwrap();
        let updated_live = state.live_providers(&initial_cfg);
        assert_eq!(updated_live[0].available_quota_pct, 25);

        let mut new_cfg = initial_cfg.clone();
        new_cfg.max_prioritized_projects = 4;
        let saved = state.update_settings(new_cfg).unwrap();
        assert_eq!(saved.max_prioritized_projects, 4);

        let appearance = state
            .update_appearance(&serde_json::json!({
                "ui": {"themeMode": "light", "fontSize": 2},
                "terminal": {"colorPreset": "dracula"}
            }))
            .unwrap();
        assert_eq!(appearance.ui.font_size, 11);
        // A settings form loaded before the appearance change cannot revert it.
        let after_form_save = state.update_settings(initial_cfg.clone()).unwrap();
        assert_eq!(after_form_save.appearance(), appearance);
        assert_eq!(
            LocalConfig::load_from(&state.config_path).appearance(),
            appearance
        );

        let layout = state
            .update_layout(&serde_json::json!({
                "projectsSidebar": {"collapsed": true, "width": 100},
                "agentsColumn": {"width": 400}
            }))
            .unwrap();
        assert!(layout.projects_sidebar.collapsed);
        assert_eq!(layout.projects_sidebar.width, 180);
        assert_eq!(layout.agents_column.width, 400);
        // Saving the Settings form must not overwrite the layout.
        let after_form_save = state.update_settings(initial_cfg.clone()).unwrap();
        assert_eq!(after_form_save.layout, layout);
        assert_eq!(LocalConfig::load_from(&state.config_path).layout, layout);

        let mut invalid_cfg = initial_cfg.clone();
        invalid_cfg.providers.clear();
        assert!(state.update_settings(invalid_cfg).is_err());

        let signin_spec = state.resolve_signin_spec("claude-personal").unwrap();
        assert_eq!(signin_spec.args, vec!["auth", "login"]);
        assert!(state.resolve_signin_spec("missing").is_err());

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
        assert_eq!(file_state.current_config().max_prioritized_projects, 2);

        let _ = fs::remove_dir_all(&dir);
    }

    struct StubLiveness(bool);
    impl SessionLivenessProbe for StubLiveness {
        fn is_tmux_session_alive(&self, _tmux_session: &str) -> bool {
            self.0
        }
    }

    struct StubRunner(ProviderKind);
    impl crate::application::ports::AgentRunner for StubRunner {
        fn provider_kind(&self) -> ProviderKind {
            self.0.clone()
        }
        fn build_command(
            &self,
            req: &crate::application::ports::SessionRequest,
        ) -> Result<crate::application::ports::AgentCommandSpec, String> {
            Ok(crate::application::ports::AgentCommandSpec {
                program: "stub".into(),
                args: vec![],
                env: vec![],
                working_dir: req.working_dir.clone(),
                command_preview: "stub --run".into(),
            })
        }
        fn launch_session(
            &self,
            _req: &crate::application::ports::SessionRequest,
        ) -> Result<crate::application::ports::SessionOutcome, String> {
            Ok(crate::application::ports::SessionOutcome {
                status: SessionStatus::Completed,
                exit_code: Some(0),
                tmux_session: Some("kleiber-s-test".into()),
                output_summary: "completed cleanly".into(),
                raw_lines: vec!["ok".into()],
            })
        }
    }

    struct StubResolver {
        claude: StubRunner,
        agy: StubRunner,
    }
    impl RunnerResolver for StubResolver {
        fn resolve(
            &self,
            kind: &ProviderKind,
        ) -> Result<&dyn crate::application::ports::AgentRunner, String> {
            match kind {
                ProviderKind::ClaudeCli => Ok(&self.claude),
                _ => Ok(&self.agy),
            }
        }
    }

    struct StubGate(bool);
    impl GateRunner for StubGate {
        fn detect_gate_command(&self, _project_path: &str) -> Option<String> {
            Some("sh .gate".into())
        }
        fn run_gate(
            &self,
            _project_path: &str,
            command: &str,
        ) -> Result<crate::domain::gate::GateEvaluation, String> {
            Ok(crate::domain::gate::GatePolicy::evaluate(
                Some(command.into()),
                Some(if self.0 { 0 } else { 1 }),
                if self.0 { "GREEN" } else { "RED" },
            ))
        }
    }

    struct StubCleanupWorktrees(bool);

    impl WorktreeManager for StubCleanupWorktrees {
        fn ensure_worktree(
            &self,
            _: &str,
            _: &crate::domain::worktree::WorktreePlan,
        ) -> Result<String, String> {
            unreachable!()
        }

        fn status(
            &self,
            _: &str,
            _: &str,
            _: &str,
        ) -> Result<crate::domain::worktree::WorktreeStatus, String> {
            Ok(crate::domain::worktree::WorktreeStatus {
                has_uncommitted_changes: self.0,
                commits_ahead: 1,
            })
        }

        fn fast_forward(&self, _: &str, _: &str) -> Result<bool, String> {
            Ok(false)
        }

        fn remove(&self, _: &str, _: &str, branch: Option<&str>) -> Result<(), String> {
            assert!(branch.is_none());
            Ok(())
        }
    }

    #[test]
    fn app_state_orchestrates_launches_gates_batches_and_dead_tmux_guards() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-cmd-orchestration-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut state = AppState::in_memory();
        state.liveness = Arc::new(StubLiveness(false));
        state.runners = Arc::new(StubResolver {
            claude: StubRunner(ProviderKind::ClaudeCli),
            agy: StubRunner(ProviderKind::AgyCli),
        });
        state.gate_runner = Arc::new(StubGate(true));

        let err = state.ensure_tmux_alive("kleiber-dead").unwrap_err();
        assert!(err.contains("no longer active"));

        state.liveness = Arc::new(StubLiveness(true));
        assert!(state.ensure_tmux_alive("kleiber-live").is_ok());

        let rec = state.recommend(TaskComplexity::Standard, None).unwrap();
        assert!(!rec.provider_id.is_empty());

        state
            .register_project_with_memory(RegisterProjectCommand {
                id: "p-orch".into(),
                name: "Orchestration".into(),
                relative_path: dir.to_str().unwrap().to_string(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Prioritized,
            })
            .unwrap();

        create_task(
            state.sqlite.as_ref(),
            state.sqlite.as_ref(),
            NewTaskInput {
                id: "t-orch-1".into(),
                project_id: "p-orch".into(),
                external_code: None,
                title: "Verify release workflow".into(),
                description: "Run gate".into(),
                status: KanbanStatus::Todo,
                priority: crate::domain::task::TaskPriority::High,
                complexity: TaskComplexity::Standard,
                verification_command: Some("sh .gate".into()),
                depends_on: vec![],
                blocked_by: None,
            },
        )
        .unwrap();

        let plan = state
            .prepare_launch(&LaunchTaskInput {
                task_id: "t-orch-1".into(),
                mode: ExecutionMode::Orchestrator,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
                initial_message: None,
                resume: false,
            })
            .unwrap();
        assert_eq!(plan.recommendation.provider_id, "claude-personal");

        let mut launched = state
            .launch_session(&LaunchTaskInput {
                task_id: "t-orch-1".into(),
                mode: ExecutionMode::Orchestrator,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
                initial_message: None,
                resume: false,
            })
            .unwrap();
        assert_eq!(launched.status, SessionStatus::Completed);

        launched.worktree_path = Some("/wt/p-orch/t-orch-1".into());
        SessionRepository::save(state.sqlite.as_ref(), &launched).unwrap();
        state.worktrees = Arc::new(StubCleanupWorktrees(false));
        let verified = state.verify_gate(&launched.id).unwrap();
        assert!(verified.task_closed);
        assert_eq!(verified.worktree_releases.len(), 1);
        let release = &verified.worktree_releases[0];
        assert_eq!(release.branch, "kleiber/t-orch-1");
        assert!(release.branch_kept && release.removed && !release.merged);
        assert!(!verified.memory_updated);

        assert_eq!(
            get_telemetry_overview(state.sqlite.as_ref())
                .unwrap()
                .total_runs,
            1
        );

        let batch = state
            .run_batch(&BatchRunRequest {
                project_id: Some("p-orch".into()),
                max_tasks: 2,
            })
            .unwrap();
        assert_eq!(batch.closed, 0);

        // Moving a task with an active session to Done closes its running session cleanly.
        let mut live_sess = launched.clone();
        live_sess.id = "sess-live-close".into();
        live_sess.status = SessionStatus::Running;
        live_sess.tmux_session = Some("kleiber-nonexistent-cleanup-test".into());
        SessionRepository::save(state.sqlite.as_ref(), &live_sess).unwrap();
        state.worktrees = Arc::new(StubCleanupWorktrees(true));
        let moved = state
            .move_task_with_cleanup("t-orch-1", KanbanStatus::Done)
            .unwrap();
        assert_eq!(moved.task.status(), KanbanStatus::Done);
        assert_eq!(
            moved.worktree_releases.len(),
            1,
            "deduplicates worktree paths"
        );
        let kept = &moved.worktree_releases[0];
        assert!(kept.branch_kept && !kept.removed);
        assert_eq!(kept.worktree_path, "/wt/p-orch/t-orch-1");
        let payload = serde_json::to_value(&moved).unwrap();
        assert_eq!(payload["status"], "done");
        assert_eq!(
            payload["worktree_releases"][0]["branch"],
            "kleiber/t-orch-1"
        );

        assert_eq!(
            SessionRepository::find_by_id(state.sqlite.as_ref(), "sess-live-close")
                .unwrap()
                .unwrap()
                .status,
            SessionStatus::Completed
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_state_keeps_sibling_sessions_isolated_across_cleanup_verify_failover_and_polling() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-cmd-multi-session-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        struct LiveRunner(ProviderKind);
        impl crate::application::ports::AgentRunner for LiveRunner {
            fn provider_kind(&self) -> ProviderKind {
                self.0.clone()
            }
            fn build_command(
                &self,
                req: &crate::application::ports::SessionRequest,
            ) -> Result<crate::application::ports::AgentCommandSpec, String> {
                Ok(crate::application::ports::AgentCommandSpec {
                    program: "stub".into(),
                    args: vec![],
                    env: vec![],
                    working_dir: req.working_dir.clone(),
                    command_preview: "stub --live".into(),
                })
            }
            fn launch_session(
                &self,
                req: &crate::application::ports::SessionRequest,
            ) -> Result<crate::application::ports::SessionOutcome, String> {
                Ok(crate::application::ports::SessionOutcome {
                    status: SessionStatus::Running,
                    exit_code: None,
                    tmux_session: Some(format!("kleiber-{}", req.session_id)),
                    output_summary: "live".into(),
                    raw_lines: vec!["live".into()],
                })
            }
        }
        struct LiveResolver {
            claude: LiveRunner,
            agy: LiveRunner,
        }
        impl RunnerResolver for LiveResolver {
            fn resolve(
                &self,
                kind: &ProviderKind,
            ) -> Result<&dyn crate::application::ports::AgentRunner, String> {
                match kind {
                    ProviderKind::ClaudeCli => Ok(&self.claude),
                    _ => Ok(&self.agy),
                }
            }
        }
        struct PollingProbe;
        impl SessionLivenessProbe for PollingProbe {
            fn is_tmux_session_alive(&self, _tmux_session: &str) -> bool {
                true
            }
            fn capture_tmux_pane(&self, tmux_session: &str) -> Result<String, String> {
                if tmux_session.contains("t-multi-2") {
                    Ok("Do you want to proceed? Allow once".into())
                } else {
                    Ok("Working...".into())
                }
            }
        }

        let mut state = AppState::in_memory();
        state.liveness = Arc::new(PollingProbe);
        state.runners = Arc::new(LiveResolver {
            claude: LiveRunner(ProviderKind::ClaudeCli),
            agy: LiveRunner(ProviderKind::AgyCli),
        });
        state.gate_runner = Arc::new(StubGate(true));

        state
            .register_project_with_memory(RegisterProjectCommand {
                id: "p-multi".into(),
                name: "Multi".into(),
                relative_path: dir.to_str().unwrap().to_string(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Prioritized,
            })
            .unwrap();

        for (tid, title) in [("t-multi-1", "First task"), ("t-multi-2", "Second task")] {
            create_task(
                state.sqlite.as_ref(),
                state.sqlite.as_ref(),
                NewTaskInput {
                    id: tid.into(),
                    project_id: "p-multi".into(),
                    external_code: None,
                    title: title.into(),
                    description: String::new(),
                    status: KanbanStatus::Todo,
                    priority: crate::domain::task::TaskPriority::High,
                    complexity: TaskComplexity::Standard,
                    verification_command: Some("sh .gate".into()),
                    depends_on: vec![],
                    blocked_by: None,
                },
            )
            .unwrap();
        }

        let s1 = state
            .launch_session(&LaunchTaskInput {
                task_id: "t-multi-1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
                initial_message: None,
                resume: false,
            })
            .unwrap();
        let s2 = state
            .launch_session(&LaunchTaskInput {
                task_id: "t-multi-2".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("antigravity".into()),
                initial_message: None,
                resume: false,
            })
            .unwrap();
        assert_eq!(s1.status, SessionStatus::Running);
        assert_eq!(s2.status, SessionStatus::Running);

        // Detached polling detects needs-input on t-multi-2 only.
        let mut tracker = DetachedSessionTracker::default();
        let events = state.poll_detached_events(&mut tracker).unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            DetachedSessionEvent::NeedsInput { tmux_session, .. }
            if tmux_session == s2.tmux_session.as_deref().unwrap()
        ));

        // Failover on s1 succeeds and leaves s2 running.
        let fo = state.failover(&s1.id).unwrap();
        assert_eq!(fo.new_session.task_id, "t-multi-1");
        assert_eq!(
            SessionRepository::find_by_id(state.sqlite.as_ref(), &s2.id)
                .unwrap()
                .unwrap()
                .status,
            SessionStatus::Running
        );

        // Closing t-multi-1 via move_task_with_cleanup leaves s2 running.
        state
            .move_task_with_cleanup("t-multi-1", KanbanStatus::Done)
            .unwrap();
        assert_eq!(
            SessionRepository::find_by_id(state.sqlite.as_ref(), &s2.id)
                .unwrap()
                .unwrap()
                .status,
            SessionStatus::Running
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_state_onboards_cloned_workspace_persists_in_sqlite_and_picks_directory() {
        use crate::application::ports::DirectoryState;
        use crate::domain::onboarding::{OnboardingMode, OnboardingStage};

        let dir = std::env::temp_dir().join(format!("kleiber-cmd-onboard-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let target = dir.join("backoffice");
        let target_str = target.to_str().unwrap().to_string();

        struct StubCloneProvisioner;
        impl WorkspaceProvisioner for StubCloneProvisioner {
            fn inspect_directory(&self, path: &str) -> Result<DirectoryState, String> {
                if std::path::Path::new(path).exists() {
                    Ok(DirectoryState::NonEmptyDir)
                } else {
                    Ok(DirectoryState::Missing)
                }
            }
            fn is_git_repository(&self, path: &str) -> bool {
                std::path::Path::new(path).join(".git").exists()
            }
            fn create_directory(&self, path: &str) -> Result<(), String> {
                fs::create_dir_all(path).map_err(|e| e.to_string())
            }
            fn clone_repository(&self, _url: &str, target_path: &str) -> Result<(), String> {
                let p = std::path::Path::new(target_path);
                fs::create_dir_all(p.join(".git")).map_err(|e| e.to_string())?;
                fs::write(
                    p.join("README.md"),
                    "# Backoffice\n\nModern administration portal for operations.\n",
                )
                .map_err(|e| e.to_string())?;
                fs::write(
                    p.join("package.json"),
                    r#"{"dependencies":{"next":"15.0.0","react":"19.0.0"}}"#,
                )
                .map_err(|e| e.to_string())?;
                fs::write(p.join("tsconfig.json"), "{}").map_err(|e| e.to_string())?;
                Ok(())
            }
            fn init_git_repository(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
        }
        struct StubDirPicker;
        impl DirectoryPicker for StubDirPicker {
            fn pick_directory(&self) -> Result<Option<String>, String> {
                Ok(Some("~/Projects/picked".into()))
            }
        }

        let mut state = AppState::in_memory();
        state.provisioner = Arc::new(StubCloneProvisioner);
        state.directory_picker = Arc::new(StubDirPicker);

        assert_eq!(
            state.pick_workspace_directory().unwrap().as_deref(),
            Some("~/Projects/picked")
        );

        let mut stages = Vec::new();
        let report = state
            .onboard_workspace_with_progress(
                OnboardingRequest {
                    id: None,
                    mode: OnboardingMode::GitClone,
                    name: "Backoffice".into(),
                    target_path: target_str.clone(),
                    repository_url: Some("https://github.com/org/Backoffice".into()),
                    kind: None,
                    init_git: false,
                    phase: ProjectPhase::Active,
                    bootstrap_memory: true,
                    workflow: None,
                },
                |ev| stages.push(ev.stage),
            )
            .unwrap();

        assert_eq!(report.project.id(), "backoffice");
        assert_eq!(report.project.name(), "Backoffice");
        assert!(report.memory_bootstrapped);
        assert!(report.analysis.has_readme);
        assert!(report.analysis.stack.contains(&"Next.js".to_string()));
        assert!(report.analysis.stack.contains(&"React".to_string()));
        assert!(report.analysis.stack.contains(&"TypeScript".to_string()));
        assert_eq!(stages.last(), Some(&OnboardingStage::Completed));
        assert!(target.join("MEMORY.md").is_file());
        assert!(report.conventions_written);
        let kleiber_md = fs::read_to_string(target.join("KLEIBER.md")).unwrap();
        assert!(kleiber_md.contains("- **Workflow**: external"));
        assert!(kleiber_md.contains("## 8. Data and secrets"));
        let exclude = fs::read_to_string(target.join(".git/info/exclude")).unwrap();
        assert!(exclude.contains("KLEIBER.md\nMEMORY.md\n"));
        assert_eq!(list_projects(state.sqlite.as_ref()).unwrap().len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn app_state_drives_god_mode_controls_runs_and_persists_its_limit() {
        use crate::domain::god_mode::GodModeStatus;
        use crate::infrastructure::notifications::fanout::CallbackNotifier;

        let dir = std::env::temp_dir().join(format!("kleiber-cmd-god-mode-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut state = AppState::in_memory();
        state.config_path = dir.join("config.json");
        state.liveness = Arc::new(StubLiveness(true));
        state.runners = Arc::new(StubResolver {
            claude: StubRunner(ProviderKind::ClaudeCli),
            agy: StubRunner(ProviderKind::AgyCli),
        });
        state.gate_runner = Arc::new(StubGate(true));
        let notified = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = notified.clone();
        state.attach_desktop_notifier(Arc::new(CallbackNotifier::new(Box::new(
            move |title, _| sink.lock().unwrap().push(title.to_string()),
        ))));

        state
            .register_project_with_memory(RegisterProjectCommand {
                id: "p-god".into(),
                name: "God Mode".into(),
                relative_path: dir.to_str().unwrap().to_string(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Active,
            })
            .unwrap();
        for (id, priority) in [
            ("t-god-1", crate::domain::task::TaskPriority::High),
            ("t-god-2", crate::domain::task::TaskPriority::Low),
        ] {
            create_task(
                state.sqlite.as_ref(),
                state.sqlite.as_ref(),
                NewTaskInput {
                    id: id.into(),
                    project_id: "p-god".into(),
                    external_code: None,
                    title: id.into(),
                    description: String::new(),
                    status: KanbanStatus::Todo,
                    priority,
                    complexity: TaskComplexity::Light,
                    verification_command: None,
                    depends_on: vec![],
                    blocked_by: None,
                },
            )
            .unwrap();
        }

        assert!(state.reconcile_on_startup().unwrap().is_empty());
        assert!(!state.god_mode_is_enabled());
        let overview = state.god_mode_overview().unwrap();
        assert_eq!(overview.snapshot.status, GodModeStatus::Off);
        assert_eq!(overview.queued.len(), 2);
        // Off: ticks never launch anything.
        assert!(state.god_mode_tick().unwrap().is_empty());

        // Per-project opt-out.
        assert_eq!(
            state.set_project_god_mode_excluded("p-god", true).unwrap(),
            vec!["p-god".to_string()]
        );
        assert!(state.god_mode_overview().unwrap().queued.is_empty());
        state.set_project_god_mode_excluded("p-god", false).unwrap();

        // The limit is clamped, applied and persisted; a stale settings form keeps it.
        assert_eq!(state.set_god_mode_limit(99).unwrap().max_concurrent, 8);
        assert_eq!(
            LocalConfig::load_from(&state.config_path).god_mode_max_concurrent,
            8
        );
        let mut stale = state.current_config();
        stale.god_mode_max_concurrent = 1;
        assert_eq!(
            state
                .update_settings(stale)
                .unwrap()
                .god_mode_max_concurrent,
            8
        );
        state.set_god_mode_limit(2).unwrap();

        // On: one task per project per tick, run unattended to a green gate.
        assert!(state.set_god_mode_enabled(true).unwrap().enabled);
        let launches = state.god_mode_tick().unwrap();
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].task_id, "t-god-1");
        let report = state.god_mode_run(&launches[0]).unwrap();
        assert_eq!(
            report.outcome,
            crate::application::god_mode::GodModeTaskOutcome::Done
        );
        assert!(state.release_task_worktrees("t-god-1").is_empty());

        // Stop all turns it off; the next task is not launched.
        let next = state.god_mode_tick().unwrap();
        assert_eq!(next[0].task_id, "t-god-2");
        let stopped = state.god_mode_stop_all().unwrap();
        assert_eq!(stopped.stopped_tasks, vec!["t-god-2".to_string()]);
        assert_eq!(
            state.god_mode_snapshot().unwrap().status,
            GodModeStatus::Off
        );
        assert!(state.set_god_mode_enabled(false).is_ok());

        assert!(state.answer_input("missing", "answer").is_err());
        assert!(notified.lock().unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_validated_clipboard_text_through_narrow_clipboard_port() {
        struct RecordingClipboard {
            writes: Mutex<Vec<String>>,
            fail: bool,
        }
        impl crate::application::ports::ClipboardWriter for RecordingClipboard {
            fn write_text(&self, text: &str) -> Result<(), String> {
                if self.fail {
                    return Err("pasteboard unavailable".into());
                }
                self.writes.lock().unwrap().push(text.to_string());
                Ok(())
            }
        }

        let mut state = AppState::in_memory();
        let recorder = Arc::new(RecordingClipboard {
            writes: Mutex::new(Vec::new()),
            fail: false,
        });
        state.clipboard = recorder.clone();

        state
            .write_clipboard_text("Línea 1: café 🚀\nLínea 2: niño ✨")
            .unwrap();
        assert_eq!(
            *recorder.writes.lock().unwrap(),
            vec!["Línea 1: café 🚀\nLínea 2: niño ✨".to_string()]
        );

        assert!(state.write_clipboard_text("").is_err());
        let huge = "a".repeat(crate::domain::session::MAX_CLIPBOARD_TEXT_BYTES + 1);
        assert!(state.write_clipboard_text(&huge).is_err());
        assert_eq!(recorder.writes.lock().unwrap().len(), 1);

        state.clipboard = Arc::new(RecordingClipboard {
            writes: Mutex::new(Vec::new()),
            fail: true,
        });
        assert_eq!(
            state.write_clipboard_text("hi").unwrap_err(),
            "pasteboard unavailable"
        );
    }

    #[test]
    fn new_sessions_use_the_saved_terminal_permission_mode() {
        use crate::domain::permission::TerminalPermissionMode;

        let state = AppState::in_memory();
        let mut next = state.current_config();
        next.terminal_permission_mode = TerminalPermissionMode::Auto;
        state.update_settings(next).unwrap();

        let cfg = state.current_config();
        let ctx = state.session_context(&cfg, &cfg.providers);
        assert_eq!(ctx.permission_mode, TerminalPermissionMode::Auto);
    }

    #[test]
    fn creates_tasks_with_images_and_deletes_them_with_their_files() {
        let dir = std::env::temp_dir().join(format!("kleiber-cmd-attach-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let image = dir.join("bug.png");
        fs::write(&image, [1u8, 2, 3, 4]).unwrap();
        let root = dir.join("attachments");

        let mut state = AppState::in_memory();
        state.attachments = Arc::new(FsAttachmentStore::new(root.clone()));
        state
            .register_project_with_memory(RegisterProjectCommand {
                id: "p-img".into(),
                name: "Img".into(),
                relative_path: dir.to_str().unwrap().to_string(),
                kind: ProjectKind::NonCodeWorkspace,
                phase: ProjectPhase::Prioritized,
            })
            .unwrap();
        let input = |id: &str| NewTaskInput {
            id: id.into(),
            project_id: "p-img".into(),
            external_code: None,
            title: "Fix layout".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: crate::domain::task::TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        };

        let task = state
            .create_task(input("t-img"), &[image.to_str().unwrap().to_string()])
            .unwrap();
        assert_eq!(task.attachments().len(), 1);
        assert!(root.join("t-img/01-bug.png").exists());
        let saved = TaskRepository::find_by_id(state.sqlite.as_ref(), "t-img")
            .unwrap()
            .unwrap();
        assert_eq!(saved.attachments().len(), 1);

        let rejected = state.create_task(
            input("t-bad"),
            &[dir.join("notes.txt").to_str().unwrap().to_string()],
        );
        assert!(rejected.is_err());
        assert!(!root.join("t-bad").exists());
        assert!(TaskRepository::find_by_id(state.sqlite.as_ref(), "t-bad")
            .unwrap()
            .is_none());

        state.delete_task("t-img").unwrap();
        assert!(!root.join("t-img").exists());
        assert!(TaskRepository::find_by_id(state.sqlite.as_ref(), "t-img")
            .unwrap()
            .is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn persists_project_scoped_mcp_across_config_rewrites_and_records_session_selection() {
        use crate::application::ports::AgentCommandSpec;
        use crate::infrastructure::agents::executor::{ProcessExecutor, ProcessOutput};

        struct StubExec;
        impl ProcessExecutor for StubExec {
            fn execute(&self, _: &AgentCommandSpec) -> Result<ProcessOutput, String> {
                Ok(ProcessOutput {
                    exit_code: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }

        let dir = std::env::temp_dir().join(format!("kleiber-cmd-mcp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let env_file = dir.join("tracker.env");
        let secret_value = "TOP-SECRET-API-TOKEN-XYZ";
        fs::write(&env_file, format!("TRACKER_TOKEN={secret_value}\n")).unwrap();

        let mcp_dir = dir.join("tmp-mcp");
        let mut state = AppState::in_memory();
        state.config_path = dir.join("config.json");
        state.runners = Arc::new(AgentRunnerRegistry::with_executor(
            mcp_dir.clone(),
            Arc::new(StubExec),
        ));

        let stale_before_register = state.current_config();
        let tracker = McpServerSpec {
            name: "acme-tracker".into(),
            capabilities: vec!["tracker".into()],
            estimated_schema_tokens: 12_000,
            projects: vec!["acme-backoffice".into()],
            command: Some("~/.local/bin/uvx".into()),
            args: vec!["mcp-tracker".into()],
            env_file: Some(env_file.display().to_string()),
        };

        // Register persists to disk.
        let catalog = state.register_mcp_server(tracker.clone()).unwrap();
        assert!(catalog.iter().any(|s| s.name == "acme-tracker"));
        assert!(LocalConfig::load_from(&state.config_path)
            .mcp_catalog
            .iter()
            .any(|s| s.name == "acme-tracker"));

        // Survives config rewrites (settings form save, appearance, layout, god mode limit).
        let after_settings = state.update_settings(stale_before_register).unwrap();
        assert!(after_settings
            .mcp_catalog
            .iter()
            .any(|s| s.name == "acme-tracker"));
        state
            .update_appearance(&serde_json::json!({"ui": {"fontSize": 14}}))
            .unwrap();
        state
            .update_layout(&serde_json::json!({"projectsSidebar": {"width": 260}}))
            .unwrap();
        state.set_god_mode_limit(3).unwrap();
        let reloaded = LocalConfig::load_from(&state.config_path);
        let persisted = reloaded
            .mcp_catalog
            .iter()
            .find(|s| s.name == "acme-tracker")
            .unwrap();
        assert_eq!(persisted.projects, vec!["acme-backoffice"]);
        assert_eq!(
            persisted.env_file.as_deref(),
            Some(env_file.to_str().unwrap())
        );

        // Register two projects and tasks: only acme-backoffice selects acme-tracker.
        for (id, name) in [
            ("acme-backoffice", "Acme Backoffice"),
            ("other-app", "Other App"),
        ] {
            state
                .register_project_with_memory(RegisterProjectCommand {
                    id: id.into(),
                    name: name.into(),
                    relative_path: dir.to_str().unwrap().to_string(),
                    kind: ProjectKind::NonCodeWorkspace,
                    phase: ProjectPhase::Active,
                })
                .unwrap();
            state
                .create_task(
                    NewTaskInput {
                        id: format!("t-{id}"),
                        project_id: id.into(),
                        external_code: Some("TKT-1".into()),
                        title: format!("Work on {id}"),
                        description: "Check ticket".into(),
                        status: KanbanStatus::Todo,
                        priority: crate::domain::task::TaskPriority::High,
                        complexity: TaskComplexity::Standard,
                        verification_command: None,
                        depends_on: vec![],
                        blocked_by: None,
                    },
                    &[],
                )
                .unwrap();
        }

        let cfg = state.current_config();
        let providers = state.live_providers(&cfg);
        let ctx = state.session_context(&cfg, &providers);

        let matched = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t-acme-backoffice".into(),
                mode: crate::domain::session::ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
                initial_message: None,
                resume: false,
            },
        )
        .unwrap();
        let persisted_matched = SessionRepository::find_by_id(state.sqlite.as_ref(), &matched.id)
            .unwrap()
            .unwrap();
        assert_eq!(persisted_matched.allowed_mcps, vec!["acme-tracker"]);
        let matched_json =
            fs::read_to_string(mcp_dir.join(format!("mcp-{}.json", matched.id))).unwrap();
        assert!(matched_json.contains("acme-tracker"));
        assert!(matched_json.contains(env_file.to_str().unwrap()));
        assert!(!matched_json.contains(secret_value));

        let other = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t-other-app".into(),
                mode: crate::domain::session::ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
                initial_message: None,
                resume: false,
            },
        )
        .unwrap();
        let persisted_other = SessionRepository::find_by_id(state.sqlite.as_ref(), &other.id)
            .unwrap()
            .unwrap();
        assert!(persisted_other.allowed_mcps.is_empty());
        let other_json =
            fs::read_to_string(mcp_dir.join(format!("mcp-{}.json", other.id))).unwrap();
        assert_eq!(other_json, r#"{"mcpServers":{}}"#);

        // Save full catalog & remove entry cleanly.
        let replaced = state.save_mcp_catalog(vec![tracker]).unwrap();
        assert_eq!(replaced.len(), 1);
        let empty = state.remove_mcp_server("acme-tracker").unwrap();
        assert!(empty.is_empty());
        assert!(state.remove_mcp_server("missing").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_state_supervises_and_suspends_manual_sessions_and_clears_input_requests_on_done() {
        let state = AppState::in_memory();
        let cfg = state.current_config();
        register_project(
            state.sqlite.as_ref(),
            RegisterProjectCommand {
                id: "p-gm-manual".into(),
                name: "Manual Sup".into(),
                relative_path: "/tmp/kleiber-manual-sup".into(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Active,
            },
            cfg.max_prioritized_projects,
        )
        .unwrap();
        create_task(
            state.sqlite.as_ref(),
            state.sqlite.as_ref(),
            NewTaskInput {
                id: "t-sup".into(),
                project_id: "p-gm-manual".into(),
                external_code: None,
                title: "Manual supervised task".into(),
                description: String::new(),
                status: KanbanStatus::InProgress,
                priority: crate::domain::task::TaskPriority::High,
                complexity: TaskComplexity::Standard,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            },
        )
        .unwrap();
        let req = InputRequest::open(
            "t-sup",
            "p-gm-manual",
            crate::domain::god_mode::NeedsInputKind::DecisionRequired,
            "Waiting",
            "Ship it?",
            42,
        )
        .unwrap();
        crate::application::ports::InputRequestRepository::save_input_request(
            state.sqlite.as_ref(),
            &req,
        )
        .unwrap();

        SessionRepository::save(
            state.sqlite.as_ref(),
            &SessionRecord {
                id: "sess-manual-sup".into(),
                project_id: "p-gm-manual".into(),
                task_id: "t-sup".into(),
                provider_id: "claude-personal".into(),
                provider_name: "Claude Code".into(),
                provider_kind: ProviderKind::ClaudeCli,
                model: "sonnet".into(),
                effort: crate::domain::routing::ModelEffort::Medium,
                mode: ExecutionMode::Conductor,
                status: SessionStatus::Running,
                allowed_mcps: vec![],
                estimated_mcp_tokens_saved: 0,
                rtk_enabled: false,
                log_path: String::new(),
                tmux_session: Some("kleiber-nonexistent-test-session".into()),
                command_preview: "claude".into(),
                started_at_unix: 1,
                finished_at_unix: None,
                exit_code: None,
                output_summary: String::new(),
                worktree_path: None,
            },
        )
        .unwrap();

        // When God Mode is off, supervision is a no-op.
        assert!(state.god_mode_supervise_manual().unwrap().is_empty());

        // Suspending a running manual session marks it Completed while keeping task open.
        // Re-save as Running since reconcile_live_sessions marked the non-existent tmux ended.
        let mut rec = SessionRepository::find_by_id(state.sqlite.as_ref(), "sess-manual-sup")
            .unwrap()
            .unwrap();
        rec.status = SessionStatus::Running;
        SessionRepository::save(state.sqlite.as_ref(), &rec).unwrap();
        let suspended = state.god_mode_suspend_session("sess-manual-sup").unwrap();
        assert_eq!(suspended.status, SessionStatus::Completed);

        // Moving task to Done auto-resolves open input requests for it.
        let done = state
            .move_task_with_cleanup("t-sup", KanbanStatus::Done)
            .unwrap();
        assert_eq!(done.task.status(), KanbanStatus::Done);
        let open = crate::application::ports::InputRequestRepository::list_input_requests(
            state.sqlite.as_ref(),
        )
        .unwrap()
        .into_iter()
        .filter(InputRequest::is_open)
        .count();
        assert_eq!(open, 0);

        // Project Lead thread roundtrip, subagent event sync, and provider failover.
        let initial = state.read_lead_thread("p-gm-manual").unwrap();
        assert!(initial.messages.iter().any(|m| m.text.contains("Done")));

        let reported = state
            .report_subagent_to_lead(
                "p-gm-manual",
                "t-sup",
                Some("sess-manual-sup"),
                "Subagent finished all checks.",
            )
            .unwrap();
        assert!(reported
            .messages
            .iter()
            .any(|m| m.text.contains("Subagent finished all checks.")));

        let switched = state.failover_lead("p-gm-manual", None).unwrap();
        assert!(!switched.provider_id.is_empty());

        let saved = state
            .save_lead_thread(
                "p-gm-manual",
                "# Project Lead Thread\n\n## Summary\nUpdated summary\n\n## Thread\n",
            )
            .unwrap();
        assert_eq!(saved.summary, "Updated summary");
    }
}
