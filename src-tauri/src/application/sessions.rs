use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::application::attachments::resolve_attachments;
use crate::application::kanban::read_project_memory;
use crate::application::ports::{
    AttachmentStore, MemoryStore, ProjectRepository, RunnerResolver, SessionLivenessProbe,
    SessionLogStore, SessionRepository, SessionRequest, TaskRepository, WorktreeManager,
};
use crate::domain::context_pack::{ContextPack, ContextPackBuilder, ContextPackInput};
use crate::domain::handoff::handoff_prompt_section;
use crate::domain::mcp::{McpSelection, McpSelectionContext, McpServerSpec, ZeroBloatMcpSelector};
use crate::domain::permission::TerminalPermissionMode;
use crate::domain::project::ProjectKind;
use crate::domain::routing::{ModelRecommendation, ProviderProfile, RoutingPolicy};
use crate::domain::session::{
    detect_rate_limit, ExecutionMode, InputPromptWatcher, SessionConcurrencyPolicy,
    SessionLogEntry, SessionRecord, SessionStatus,
};
use crate::domain::task::KanbanStatus;
use crate::domain::worktree::{worktree_brief_note, WorktreePlan};

/// Runtime binary/profile overrides per provider id (loaded from `~/.kleiber/config.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderRuntimeSettings {
    pub provider_id: String,
    pub binary: Option<String>,
    pub config_dir: Option<String>,
}

/// Request from the UI to preview or launch a task session.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LaunchTaskInput {
    pub task_id: String,
    pub mode: ExecutionMode,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    pub provider_override: Option<String>,
    #[serde(default)]
    pub initial_message: Option<String>,
    #[serde(default)]
    pub resume: bool,
}

/// Transparent pre-flight plan shown in the Smart Launcher before execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchPlan {
    pub project_id: String,
    pub project_name: String,
    pub working_dir: String,
    pub task_id: String,
    pub task_title: String,
    pub mode: ExecutionMode,
    pub recommendation: ModelRecommendation,
    pub mcp_selection: McpSelection,
    pub context_pack: ContextPack,
    pub rtk_enabled: bool,
    pub command_preview: String,
    /// True when the launch continues the previous CLI conversation (`--continue`).
    #[serde(default)]
    pub resume: bool,
}

/// Saved handoff that a fresh session on another provider continues from.
pub struct SessionHandoff<'a> {
    pub markdown: &'a str,
    pub path: &'a str,
}

/// Log stream holding the notes the operator attached to a resume.
pub const OPERATOR_STREAM: &str = "operator";

/// Bundled dependencies for session orchestration use cases.
pub struct SessionUseCaseContext<'a> {
    pub projects: &'a dyn ProjectRepository,
    pub tasks: &'a dyn TaskRepository,
    pub memory: &'a dyn MemoryStore,
    pub sessions: &'a dyn SessionRepository,
    pub logs: &'a dyn SessionLogStore,
    pub runners: &'a dyn RunnerResolver,
    pub providers: &'a [ProviderProfile],
    pub runtime_settings: &'a [ProviderRuntimeSettings],
    pub mcp_catalog: &'a [McpServerSpec],
    pub rtk_enabled: bool,
    /// Git worktree isolation for concurrent sessions in one repository (`None` = disabled).
    pub worktrees: Option<&'a dyn WorktreeManager>,
    /// Where task images live, so the brief can point the agent at them (`None` = no images).
    pub attachments: Option<&'a dyn AttachmentStore>,
    /// Operator's default permission mode for new interactive terminals.
    pub permission_mode: TerminalPermissionMode,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn select_providers_pool(
    providers: &[ProviderProfile],
    runners: &dyn RunnerResolver,
    provider_override: Option<&str>,
) -> Result<Vec<ProviderProfile>, String> {
    if let Some(id) = provider_override.filter(|s| !s.trim().is_empty()) {
        let found = providers
            .iter()
            .find(|p| p.id == id && p.enabled)
            .cloned()
            .ok_or_else(|| format!("provider '{id}' is not configured or enabled"))?;
        if !runners.supports(&found.kind) {
            return Err(format!(
                "{} has no launch adapter in this version of Kleiber, so it cannot start sessions yet. Pick Claude Code, Antigravity or Codex CLI for this task.",
                found.display_name
            ));
        }
        return Ok(vec![found]);
    }
    // Providers without an adapter stay configured but are never routed to.
    let launchable: Vec<ProviderProfile> = providers
        .iter()
        .filter(|p| runners.supports(&p.kind))
        .cloned()
        .collect();
    if launchable.iter().all(|p| !p.enabled) {
        return Err(
            "No enabled provider can launch sessions yet. Enable Claude Code, Antigravity or Codex CLI in Settings → Providers."
                .to_string(),
        );
    }
    Ok(launchable)
}

fn runtime_for(
    settings: &[ProviderRuntimeSettings],
    provider_id: &str,
) -> (Option<String>, Option<String>) {
    settings
        .iter()
        .find(|s| s.provider_id == provider_id)
        .map(|s| (s.binary.clone(), s.config_dir.clone()))
        .unwrap_or((None, None))
}

/// Prepares a deterministic fresh-context launch plan without executing any external process.
pub fn prepare_task_launch(
    ctx: &SessionUseCaseContext<'_>,
    input: &LaunchTaskInput,
) -> Result<LaunchPlan, String> {
    let task = ctx
        .tasks
        .find_by_id(&input.task_id)?
        .ok_or_else(|| format!("task '{}' does not exist", input.task_id))?;

    let project = ctx
        .projects
        .find_by_id(task.project_id())?
        .ok_or_else(|| format!("project '{}' does not exist", task.project_id()))?;
    ctx.memory.ensure_workspace(project.relative_path())?;

    let picked = input
        .provider_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let previous_provider = if input.resume {
        latest_task_session(ctx.sessions, project.id(), task.id())?.map(|s| s.provider_id)
    } else {
        None
    };
    // Only the CLI that held a conversation can continue it.
    let resume = input.resume
        && previous_provider
            .as_deref()
            .map_or(true, |previous| picked.map_or(true, |id| id == previous));
    let reopened = previous_provider
        .as_deref()
        .filter(|_| resume)
        .and_then(|id| ctx.providers.iter().find(|p| p.id == id && p.enabled));
    // Reopening ignores quota: the operator fails over from the reopened session if needed.
    let (recommendation, resume) = match reopened {
        Some(profile) => (RoutingPolicy::pin(task.complexity(), profile), true),
        None => {
            let pool = select_providers_pool(ctx.providers, ctx.runners, picked)?;
            let routed =
                RoutingPolicy::recommend(task.complexity(), &pool).map_err(|e| e.to_string())?;
            // Nothing to reopen: no earlier session, or its provider is gone or not picked.
            (routed, false)
        }
    };

    let mcp_context = McpSelectionContext {
        project_id: Some(project.id()),
        project_name: Some(project.name()),
        required_capabilities: &input.required_capabilities,
    };
    let (mcp_selection, selected_mcp_servers) =
        ZeroBloatMcpSelector::select_with_specs(&mcp_context, ctx.mcp_catalog);
    let memory_doc = read_project_memory(ctx.projects, ctx.memory, project.id())?;
    let has_agents_md = ctx.memory.has_agents_md(project.relative_path());

    let trimmed_note = input
        .initial_message
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    // A reopened conversation already holds its own context; any other launch resumes from the
    // task's latest handoff, wherever it runs (shared tree or worktree).
    let prior_handoff = if resume {
        None
    } else {
        ctx.memory
            .latest_handoff_md(project.id(), project.relative_path(), task.id())?
    };

    let attachments = ctx
        .attachments
        .map(|store| resolve_attachments(store, &task))
        .unwrap_or_default();

    let mut context_pack = ContextPackBuilder::build(ContextPackInput {
        project: &project,
        task: &task,
        memory: &memory_doc,
        has_agents_md,
        allowed_mcps: &mcp_selection.selected_servers,
        rtk_enabled: ctx.rtk_enabled,
        handoff: prior_handoff.as_ref(),
        attachments: &attachments,
    });
    if let Some(note) = trimmed_note.as_deref() {
        context_pack
            .prompt_markdown
            .push_str(&format!("\n## Operator Note\n{note}\n"));
    }

    let runner = ctx.runners.resolve(&recommendation.provider_kind)?;
    let (provider_binary, provider_config_dir) =
        runtime_for(ctx.runtime_settings, &recommendation.provider_id);

    let preview_req = SessionRequest {
        session_id: format!("preview-{}", task.id()),
        working_dir: project.relative_path().to_string(),
        mode: input.mode,
        recommendation: recommendation.clone(),
        context_pack_md: context_pack.prompt_markdown.clone(),
        allowed_mcps: mcp_selection.selected_servers.clone(),
        mcp_servers: selected_mcp_servers,
        rtk_enabled: ctx.rtk_enabled,
        provider_binary,
        provider_config_dir,
        resume,
        resume_message: trimmed_note,
        permission_mode: ctx.permission_mode,
    };
    let spec = runner.build_command(&preview_req)?;

    Ok(LaunchPlan {
        project_id: project.id().to_string(),
        project_name: project.name().to_string(),
        working_dir: project.relative_path().to_string(),
        task_id: task.id().to_string(),
        task_title: task.title().to_string(),
        mode: input.mode,
        recommendation,
        mcp_selection,
        context_pack,
        rtk_enabled: ctx.rtk_enabled,
        command_preview: spec.command_preview,
        resume,
    })
}

fn latest_task_session(
    sessions: &dyn SessionRepository,
    project_id: &str,
    task_id: &str,
) -> Result<Option<SessionRecord>, String> {
    Ok(sessions
        .list(Some(project_id))?
        .into_iter()
        .filter(|s| s.task_id == task_id)
        .max_by_key(|s| s.started_at_unix))
}

fn next_unique_session_id(existing: &[SessionRecord], task_id: &str, started_at: u64) -> String {
    let base = format!("sess-{task_id}-{started_at}");
    if !existing.iter().any(|s| s.id == base) {
        return base;
    }
    let mut seq = 2usize;
    loop {
        let candidate = format!("{base}-{seq}");
        if !existing.iter().any(|s| s.id == candidate) {
            return candidate;
        }
        seq += 1;
    }
}

/// Launches a fresh-context session for a task, enforcing the pure domain concurrency policy,
/// moving the task to `InProgress`, persisting metadata to SQLite, and streaming logs to `.jsonl`.
pub fn launch_task_session(
    ctx: &SessionUseCaseContext<'_>,
    input: &LaunchTaskInput,
) -> Result<SessionRecord, String> {
    launch(ctx, input, None, false)
}

/// [`launch_task_session`] in the task's own worktree even when nothing else is running, so a
/// delegated agent never edits the operator's working tree. Work already begun in the main tree
/// is continued there, and projects without Git share their folder as usual.
pub fn launch_isolated_task_session(
    ctx: &SessionUseCaseContext<'_>,
    input: &LaunchTaskInput,
) -> Result<SessionRecord, String> {
    launch(ctx, input, None, true)
}

/// [`launch_task_session`] for a session that takes over another one's work.
pub fn launch_with_handoff(
    ctx: &SessionUseCaseContext<'_>,
    input: &LaunchTaskInput,
    handoff: Option<&SessionHandoff<'_>>,
) -> Result<SessionRecord, String> {
    launch(ctx, input, handoff, false)
}

fn launch(
    ctx: &SessionUseCaseContext<'_>,
    input: &LaunchTaskInput,
    handoff: Option<&SessionHandoff<'_>>,
    prefer_isolation: bool,
) -> Result<SessionRecord, String> {
    let plan = prepare_task_launch(ctx, input)?;

    // Enforce pure domain concurrency invariants: at most 1 Running session per task; in Git
    // repositories concurrent sessions get isolated worktrees, otherwise Orchestrator runs are
    // exclusive per project.
    let project_kind = ctx
        .projects
        .find_by_id(&plan.project_id)?
        .map(|p| p.kind())
        .unwrap_or(ProjectKind::NonCodeWorkspace);
    let worktrees = ctx
        .worktrees
        .filter(|_| project_kind == ProjectKind::GitRepository);
    let existing = ctx.sessions.list(Some(&plan.project_id))?;
    let concurrency = SessionConcurrencyPolicy::check_launch(
        &existing,
        &plan.project_id,
        &plan.task_id,
        plan.mode,
        worktrees.is_some(),
    )
    .map_err(|e| e.to_string())?;

    let mut context_pack_md = plan.context_pack.prompt_markdown.clone();
    let mut working_dir = plan.working_dir.clone();
    let mut worktree_path = None;
    let mut isolation_notice = None;
    // Continued work stays where it was left, even if nothing else is running any more.
    let previous = latest_task_session(ctx.sessions, &plan.project_id, &plan.task_id)?;
    let began_in_worktree = previous.as_ref().map(|s| s.worktree_path.is_some());
    let continues_in_worktree =
        (input.resume || handoff.is_some()) && began_in_worktree == Some(true);
    let isolate = concurrency.isolate_in_worktree
        || continues_in_worktree
        || (prefer_isolation && began_in_worktree != Some(false));
    if let (true, Some(manager)) = (isolate, worktrees) {
        let worktree_plan = WorktreePlan::for_task(&plan.project_id, &plan.task_id);
        match manager.ensure_worktree(&plan.working_dir, &worktree_plan) {
            Ok(path) => {
                context_pack_md.push_str(&format!("\n{}", worktree_brief_note(&worktree_plan)));
                working_dir = path.clone();
                worktree_path = Some(path);
            }
            Err(worktree_error) => {
                // Without isolation the shared-tree rules apply again (Orchestrator exclusivity).
                SessionConcurrencyPolicy::check_launch(
                    &existing,
                    &plan.project_id,
                    &plan.task_id,
                    plan.mode,
                    false,
                )
                .map_err(|e| format!("{e} (worktree isolation unavailable: {worktree_error})"))?;
                isolation_notice = Some(format!(
                    "Worktree isolation unavailable ({worktree_error}); sharing the main working tree."
                ));
            }
        }
    }

    // The brief already carries the handoff when the store returned the one just saved.
    if let Some(handoff) = handoff.filter(|h| !context_pack_md.contains(h.path)) {
        let section = handoff_prompt_section(&context_pack_md, handoff.markdown, handoff.path);
        context_pack_md.push_str(&section);
    }

    // Move task to InProgress validating dependency invariants before spawning.
    let mut task = ctx
        .tasks
        .find_by_id(&plan.task_id)?
        .ok_or_else(|| format!("task '{}' does not exist", plan.task_id))?;
    let project_tasks = ctx.tasks.list_by_project(&plan.project_id)?;
    let done_ids: HashSet<String> = project_tasks
        .iter()
        .filter(|t| t.is_done())
        .flat_map(|t| {
            let mut keys = vec![t.id().to_string()];
            if let Some(code) = t.external_code() {
                keys.push(code.to_string());
            }
            keys
        })
        .collect();
    if task.blocked_by().is_some() {
        task.unblock();
    }
    task.move_to(KanbanStatus::InProgress, &done_ids)
        .map_err(|e| e.to_string())?;
    ctx.tasks.save(&task)?;

    let started_at = now_unix();
    let session_id = next_unique_session_id(&existing, &plan.task_id, started_at);
    let log_path = ctx.logs.log_path_for(&session_id);

    let runner = ctx.runners.resolve(&plan.recommendation.provider_kind)?;
    let (provider_binary, provider_config_dir) =
        runtime_for(ctx.runtime_settings, &plan.recommendation.provider_id);
    // `--continue` with nothing saved exits at once and leaves a dead terminal: start fresh.
    let resume =
        plan.resume && runner.has_saved_conversation(&working_dir, provider_config_dir.as_deref());
    let resume_fell_back = plan.resume && !resume;

    let action_verb = if resume { "Resuming" } else { "Launching" };
    ctx.logs.append(
        &session_id,
        &SessionLogEntry {
            timestamp_unix: started_at,
            stream: "system".to_string(),
            message: format!(
                "{action_verb} {} ({}) in {:?} mode | MCPs: {:?} (saved ~{} tokens) | rtk: {} | workspace: {}",
                plan.recommendation.provider_name,
                plan.recommendation.model,
                plan.mode,
                plan.mcp_selection.selected_servers,
                plan.mcp_selection.estimated_tokens_saved,
                plan.rtk_enabled,
                worktree_path.as_deref().unwrap_or("main working tree")
            ),
        },
    )?;

    if resume_fell_back {
        ctx.logs.append(
            &session_id,
            &SessionLogEntry {
                timestamp_unix: started_at,
                stream: "system".to_string(),
                message: format!(
                    "No saved conversation for {} in this workspace; starting a fresh session instead.",
                    plan.recommendation.provider_name
                ),
            },
        )?;
    }

    if let Some(notice) = isolation_notice {
        ctx.logs.append(
            &session_id,
            &SessionLogEntry {
                timestamp_unix: started_at,
                stream: "system".to_string(),
                message: notice,
            },
        )?;
    }

    let resume_message = input
        .initial_message
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(note) = resume_message.as_deref().filter(|_| input.resume) {
        ctx.logs.append(
            &session_id,
            &SessionLogEntry {
                timestamp_unix: started_at,
                stream: OPERATOR_STREAM.to_string(),
                message: note.to_string(),
            },
        )?;
    }
    let selected_mcp_servers: Vec<McpServerSpec> = plan
        .mcp_selection
        .selected_servers
        .iter()
        .filter_map(|name| ctx.mcp_catalog.iter().find(|spec| &spec.name == name))
        .cloned()
        .collect();
    let request = SessionRequest {
        session_id: session_id.clone(),
        working_dir,
        mode: plan.mode,
        recommendation: plan.recommendation.clone(),
        context_pack_md,
        allowed_mcps: plan.mcp_selection.selected_servers.clone(),
        mcp_servers: selected_mcp_servers,
        rtk_enabled: plan.rtk_enabled,
        provider_binary,
        provider_config_dir,
        resume,
        resume_message,
        permission_mode: ctx.permission_mode,
    };
    // The plan's preview used a placeholder session and the main tree; record what really runs.
    let command_preview = runner.build_command(&request)?.command_preview;

    let mut record = SessionRecord {
        id: session_id.clone(),
        project_id: plan.project_id,
        task_id: plan.task_id,
        provider_id: plan.recommendation.provider_id,
        provider_name: plan.recommendation.provider_name,
        provider_kind: plan.recommendation.provider_kind,
        model: plan.recommendation.model,
        effort: plan.recommendation.effort,
        mode: plan.mode,
        status: SessionStatus::Running,
        allowed_mcps: plan.mcp_selection.selected_servers,
        estimated_mcp_tokens_saved: plan.mcp_selection.estimated_tokens_saved,
        rtk_enabled: plan.rtk_enabled,
        log_path,
        tmux_session: None,
        command_preview,
        started_at_unix: started_at,
        finished_at_unix: None,
        exit_code: None,
        output_summary: "Starting session...".to_string(),
        worktree_path,
    };
    // Persist the Running record before spawning so in-flight Orchestrator runs
    // immediately enforce project exclusivity against concurrent launches.
    ctx.sessions.save(&record)?;

    let outcome = match runner.launch_session(&request) {
        Ok(outcome) => outcome,
        Err(err) => {
            record.status = SessionStatus::Failed;
            record.finished_at_unix = Some(now_unix());
            record.output_summary = err.clone();
            let _ = ctx.sessions.save(&record);
            return Err(err);
        }
    };
    let finished_at = if outcome.status == SessionStatus::Running {
        None
    } else {
        Some(now_unix())
    };

    let mut combined_output = String::new();
    for line in &outcome.raw_lines {
        combined_output.push_str(line);
        combined_output.push('\n');
        ctx.logs.append(
            &session_id,
            &SessionLogEntry {
                timestamp_unix: now_unix(),
                stream: "agent".to_string(),
                message: line.clone(),
            },
        )?;
    }

    let final_status =
        if detect_rate_limit(&combined_output) || detect_rate_limit(&outcome.output_summary) {
            SessionStatus::RateLimited
        } else {
            outcome.status
        };

    record.status = final_status;
    record.tmux_session = outcome.tmux_session;
    record.finished_at_unix = finished_at;
    record.exit_code = outcome.exit_code;
    record.output_summary = outcome.output_summary;

    ctx.sessions.save(&record)?;
    Ok(record)
}

pub fn list_sessions(
    repo: &dyn SessionRepository,
    project_id: Option<&str>,
) -> Result<Vec<SessionRecord>, String> {
    let mut sessions = repo.list(project_id)?;
    sessions.sort_by_key(|a| std::cmp::Reverse(a.started_at_unix));
    Ok(sessions)
}

/// Lists sessions while reconciling stale `Running` tmux sessions whose tmux server/session no longer exists.
pub fn reconcile_live_sessions(
    repo: &dyn SessionRepository,
    liveness: &dyn SessionLivenessProbe,
    project_id: Option<&str>,
) -> Result<Vec<SessionRecord>, String> {
    let mut sessions = repo.list(project_id)?;
    let now = now_unix();
    for session in &mut sessions {
        if session.status == SessionStatus::Running {
            if let Some(tmux_name) = session.tmux_session.as_deref() {
                if !liveness.is_tmux_session_alive(tmux_name) {
                    session.status = SessionStatus::Completed;
                    session.finished_at_unix = Some(now);
                    session.output_summary =
                        "Previous tmux session ended. Start a new fresh-context session when ready."
                            .to_string();
                    repo.save(session)?;
                } else if liveness.is_tmux_pane_dead(tmux_name) {
                    // `remain-on-exit` keeps the session after the agent quits: close the record
                    // so the task can start again, and say why the agent stopped.
                    let last_words = liveness
                        .capture_tmux_pane(tmux_name)
                        .ok()
                        .and_then(|pane| last_agent_line(&pane));
                    session.status = SessionStatus::Completed;
                    session.finished_at_unix = Some(now);
                    session.output_summary = match last_words {
                        Some(line) => format!(
                            "The agent exited: {}. Start a new session when ready.",
                            line.trim_end_matches('.')
                        ),
                        None => "The agent exited. Start a new session when ready.".to_string(),
                    };
                    repo.save(session)?;
                }
            }
        }
    }
    sessions.sort_by_key(|a| std::cmp::Reverse(a.started_at_unix));
    Ok(sessions)
}

/// Last line the agent printed in a pane, skipping tmux's own `Pane is dead` banner.
fn last_agent_line(pane: &str) -> Option<String> {
    pane.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("Pane is dead"))
        .map(str::to_string)
}

pub fn read_session_logs(
    store: &dyn SessionLogStore,
    session_id: &str,
    max_entries: usize,
) -> Result<Vec<SessionLogEntry>, String> {
    store.read_recent(session_id, max_entries)
}

/// Event detected for a running Conductor tmux session whose PTY view is currently detached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetachedSessionEvent {
    NeedsInput {
        tmux_session: String,
        reason: String,
    },
    Exited {
        tmux_session: String,
    },
}

struct DetachedWatchState {
    last_snapshot: String,
    watcher: InputPromptWatcher,
    exited_emitted: bool,
}

/// Monitors detached running tmux sessions so background tabs still receive needs-input and exit events.
#[derive(Default)]
pub struct DetachedSessionTracker {
    states: HashMap<String, DetachedWatchState>,
}

impl DetachedSessionTracker {
    pub fn poll<F>(
        &mut self,
        repo: &dyn SessionRepository,
        liveness: &dyn SessionLivenessProbe,
        is_attached: F,
        now_unix: u64,
    ) -> Result<Vec<DetachedSessionEvent>, String>
    where
        F: Fn(&str) -> bool,
    {
        let sessions = repo.list(None)?;
        let mut active_tmux: HashSet<String> = HashSet::new();
        let mut events = Vec::new();

        for session in sessions {
            if session.status != SessionStatus::Running {
                continue;
            }
            let Some(tmux_name) = session.tmux_session else {
                continue;
            };
            active_tmux.insert(tmux_name.clone());

            if is_attached(&tmux_name) {
                continue;
            }

            let state =
                self.states
                    .entry(tmux_name.clone())
                    .or_insert_with(|| DetachedWatchState {
                        last_snapshot: String::new(),
                        watcher: InputPromptWatcher::new(20),
                        exited_emitted: false,
                    });

            if !liveness.is_tmux_session_alive(&tmux_name) || liveness.is_tmux_pane_dead(&tmux_name)
            {
                if !state.exited_emitted {
                    state.exited_emitted = true;
                    events.push(DetachedSessionEvent::Exited {
                        tmux_session: tmux_name,
                    });
                }
                continue;
            }

            if let Ok(captured) = liveness.capture_tmux_pane(&tmux_name) {
                let tail: String = captured
                    .lines()
                    .map(str::trim_end)
                    .filter(|line| !line.trim().is_empty())
                    .rev()
                    .take(12)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");

                if !tail.is_empty() && tail != state.last_snapshot {
                    state.last_snapshot = tail.clone();
                    if let Some(reason) = state.watcher.observe(&tail, now_unix) {
                        events.push(DetachedSessionEvent::NeedsInput {
                            tmux_session: tmux_name,
                            reason: reason.to_string(),
                        });
                    }
                }
            }
        }

        self.states.retain(|k, _| active_tmux.contains(k));
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::application::ports::{AgentCommandSpec, AgentRunner, SessionOutcome};
    use crate::domain::handoff::StoredHandoff;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::routing::{ProviderKind, TaskComplexity};
    use crate::domain::task::{NewTaskInput, Task, TaskPriority};

    struct FakeProjects(Mutex<Vec<Project>>);
    impl ProjectRepository for FakeProjects {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id() == id)
                .cloned())
        }
        fn save(&self, p: &Project) -> Result<(), String> {
            self.0.lock().unwrap().push(p.clone());
            Ok(())
        }
    }

    struct FakeTasks(Mutex<Vec<Task>>);
    impl TaskRepository for FakeTasks {
        fn list_all(&self) -> Result<Vec<Task>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn list_by_project(&self, project_id: &str) -> Result<Vec<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|t| t.project_id() == project_id)
                .cloned()
                .collect())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|t| t.id() == id)
                .cloned())
        }
        fn save(&self, task: &Task) -> Result<(), String> {
            let mut guard = self.0.lock().unwrap();
            guard.retain(|t| t.id() != task.id());
            guard.push(task.clone());
            Ok(())
        }
    }

    struct FakeMemory;
    impl MemoryStore for FakeMemory {
        fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some("# MEMORY.md\n- Clean state".into()))
        }
        fn save_memory(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
            Ok("kanban.md".into())
        }
        fn has_agents_md(&self, _: &str) -> bool {
            true
        }
    }

    struct FakeSessions(Mutex<Vec<SessionRecord>>);
    impl SessionRepository for FakeSessions {
        fn list(&self, project_id: Option<&str>) -> Result<Vec<SessionRecord>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|s| project_id.is_none_or(|pid| s.project_id == pid))
                .cloned()
                .collect())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String> {
            Ok(self.0.lock().unwrap().iter().find(|s| s.id == id).cloned())
        }
        fn save(&self, record: &SessionRecord) -> Result<(), String> {
            let mut guard = self.0.lock().unwrap();
            guard.retain(|s| s.id != record.id);
            guard.push(record.clone());
            Ok(())
        }
    }

    struct FakeLogs(Mutex<HashMap<String, Vec<SessionLogEntry>>>);
    impl SessionLogStore for FakeLogs {
        fn log_path_for(&self, session_id: &str) -> String {
            format!("~/.kleiber/logs/{session_id}.jsonl")
        }
        fn append(&self, session_id: &str, entry: &SessionLogEntry) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .entry(session_id.to_string())
                .or_default()
                .push(entry.clone());
            Ok(())
        }
        fn read_recent(
            &self,
            session_id: &str,
            max_entries: usize,
        ) -> Result<Vec<SessionLogEntry>, String> {
            let guard = self.0.lock().unwrap();
            let list = guard.get(session_id).cloned().unwrap_or_default();
            let skip = list.len().saturating_sub(max_entries);
            Ok(list.into_iter().skip(skip).collect())
        }
    }

    struct FakeRunner {
        kind: ProviderKind,
        outcome: SessionOutcome,
    }
    impl AgentRunner for FakeRunner {
        fn provider_kind(&self) -> ProviderKind {
            self.kind.clone()
        }
        fn build_command(&self, request: &SessionRequest) -> Result<AgentCommandSpec, String> {
            Ok(AgentCommandSpec {
                program: "fake-cli".into(),
                args: vec!["--model".into(), request.recommendation.model.clone()],
                env: vec![],
                working_dir: request.working_dir.clone(),
                command_preview: format!("fake-cli --model {}", request.recommendation.model),
            })
        }
        fn launch_session(&self, _: &SessionRequest) -> Result<SessionOutcome, String> {
            Ok(self.outcome.clone())
        }
    }

    struct FakeResolver {
        agy: FakeRunner,
        claude: FakeRunner,
    }
    impl RunnerResolver for FakeResolver {
        fn resolve(&self, kind: &ProviderKind) -> Result<&dyn AgentRunner, String> {
            match kind {
                ProviderKind::AgyCli => Ok(&self.agy),
                ProviderKind::ClaudeCli => Ok(&self.claude),
                other => Err(format!("adapter not available for {other:?}")),
            }
        }
    }

    fn setup_fixture(
        outcome: SessionOutcome,
    ) -> (
        FakeProjects,
        FakeTasks,
        FakeMemory,
        FakeSessions,
        FakeLogs,
        FakeResolver,
        Vec<ProviderProfile>,
        Vec<McpServerSpec>,
    ) {
        let project = Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let task = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: Some("f2".into()),
            title: "Launch fresh session".into(),
            description: "Start clean".into(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Deep,
            verification_command: Some("sh .gate".into()),
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let resolver = FakeResolver {
            agy: FakeRunner {
                kind: ProviderKind::AgyCli,
                outcome: outcome.clone(),
            },
            claude: FakeRunner {
                kind: ProviderKind::ClaudeCli,
                outcome,
            },
        };
        (
            FakeProjects(Mutex::new(vec![project])),
            FakeTasks(Mutex::new(vec![task])),
            FakeMemory,
            FakeSessions(Mutex::new(vec![])),
            FakeLogs(Mutex::new(HashMap::new())),
            resolver,
            ProviderProfile::default_reference_profiles(),
            ZeroBloatMcpSelector::default_catalog(),
        )
    }

    #[test]
    fn prepares_and_launches_conductor_session_with_collision_guard() {
        let (projects, tasks, memory, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-t1".into()),
                output_summary: "Attached to tmux session kleiber-t1".into(),
                raw_lines: vec!["tmux session started".into()],
            });
        let runtime = vec![ProviderRuntimeSettings {
            provider_id: "claude-personal".into(),
            binary: Some("claude".into()),
            config_dir: Some("~/.claude-personal".into()),
        }];
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &runtime,
            mcp_catalog: &mcps,
            rtk_enabled: true,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        let input = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Conductor,
            required_capabilities: vec![],
            provider_override: Some("claude-personal".into()),
            initial_message: Some("Secrets are uploaded, continue.".into()),
            resume: false,
        };

        // Launching a blocked task automatically clears its resolved decision blocker.
        let mut blocked = tasks.find_by_id("t1").unwrap().unwrap();
        blocked.block("Waiting for secrets").unwrap();
        tasks.save(&blocked).unwrap();

        let plan = prepare_task_launch(&ctx, &input).unwrap();
        assert_eq!(plan.recommendation.provider_id, "claude-personal");
        assert_eq!(plan.recommendation.model, "opus");
        assert_eq!(plan.mcp_selection.estimated_tokens_saved, 38_000);
        assert!(plan.command_preview.contains("opus"));
        assert!(plan
            .context_pack
            .prompt_markdown
            .contains("Secrets are uploaded, continue."));

        let record = launch_task_session(&ctx, &input).unwrap();
        assert_eq!(record.status, SessionStatus::Running);
        assert_eq!(record.tmux_session.as_deref(), Some("kleiber-t1"));
        let updated_task = tasks.find_by_id("t1").unwrap().unwrap();
        assert_eq!(updated_task.status(), KanbanStatus::InProgress);
        assert!(updated_task.blocked_by().is_none());
        assert_eq!(list_sessions(&sessions, Some("p1")).unwrap().len(), 1);
        assert_eq!(read_session_logs(&logs, &record.id, 10).unwrap().len(), 2);

        // Collision guard blocks launching another concurrent session in the same project
        let collision = launch_task_session(&ctx, &input);
        assert!(collision.is_err());

        // Reconciling with a liveness probe marks dead tmux sessions Completed and clears collision
        struct DeadProbe;
        impl SessionLivenessProbe for DeadProbe {
            fn is_tmux_session_alive(&self, _: &str) -> bool {
                false
            }
        }
        let reconciled = reconcile_live_sessions(&sessions, &DeadProbe, Some("p1")).unwrap();
        assert_eq!(reconciled[0].status, SessionStatus::Completed);
        assert!(reconciled[0].finished_at_unix.is_some());
        assert!(launch_task_session(&ctx, &input).is_ok());
    }

    struct HandoffMemory;
    impl MemoryStore for HandoffMemory {
        fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some("# MEMORY.md".into()))
        }
        fn save_memory(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
            Ok("kanban.md".into())
        }
        fn latest_handoff_md(
            &self,
            project_id: &str,
            _: &str,
            task_id: &str,
        ) -> Result<Option<StoredHandoff>, String> {
            assert_eq!((project_id, task_id), ("p1", "t1"));
            Ok(Some(StoredHandoff {
                path: "~/.kleiber/handoffs/p1/t1-failover-7.md".into(),
                markdown: "RESUME-FROM-HERE".into(),
            }))
        }
    }

    struct PathOnlyStore;
    impl AttachmentStore for PathOnlyStore {
        fn source_size(&self, _: &str) -> Result<u64, String> {
            Ok(1)
        }
        fn read_source(&self, _: &str) -> Result<Vec<u8>, String> {
            Ok(vec![])
        }
        fn store(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn read_stored(&self, _: &str) -> Result<Vec<u8>, String> {
            Ok(vec![])
        }
        fn remove(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn remove_task(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn absolute_path(&self, stored_path: &str) -> String {
            format!("/data/attachments/{stored_path}")
        }
    }

    #[test]
    fn the_launch_brief_lists_the_task_images() {
        let (projects, tasks, memory, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-t1".into()),
                output_summary: String::new(),
                raw_lines: vec![],
            });
        tasks.0.lock().unwrap()[0].attach(vec![crate::domain::attachment::TaskAttachment {
            file_name: "bug.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 3,
            stored_path: "t1/01-bug.png".into(),
        }]);
        let store = PathOnlyStore;
        macro_rules! ctx {
            ($attachments:expr) => {
                SessionUseCaseContext {
                    projects: &projects,
                    tasks: &tasks,
                    memory: &memory,
                    sessions: &sessions,
                    logs: &logs,
                    runners: &resolver,
                    providers: &providers,
                    runtime_settings: &[],
                    mcp_catalog: &mcps,
                    rtk_enabled: false,
                    worktrees: None,
                    attachments: $attachments,
                    permission_mode: Default::default(),
                }
            };
        }
        let input = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Conductor,
            required_capabilities: vec![],
            provider_override: None,
            initial_message: None,
            resume: false,
        };
        let plan = prepare_task_launch(&ctx!(Some(&store)), &input).unwrap();
        assert!(plan
            .context_pack
            .prompt_markdown
            .contains("/data/attachments/t1/01-bug.png"));

        let without = prepare_task_launch(&ctx!(None), &input).unwrap();
        assert!(!without
            .context_pack
            .prompt_markdown
            .contains("Attached Images"));
    }

    #[test]
    fn the_brief_carries_the_latest_handoff_unless_the_conversation_is_reopened() {
        let (projects, tasks, _, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-t1".into()),
                output_summary: String::new(),
                raw_lines: vec![],
            });
        let memory = HandoffMemory;
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };
        let input = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Conductor,
            required_capabilities: vec![],
            provider_override: None,
            initial_message: None,
            resume: false,
        };
        let fresh = prepare_task_launch(&ctx, &input).unwrap();
        let brief = &fresh.context_pack.prompt_markdown;
        assert!(brief.contains("RESUME-FROM-HERE"));
        assert!(brief.contains("t1-failover-7.md"));

        // Failover hands over the file it just saved: it must appear once, not twice.
        let record = launch_with_handoff(
            &ctx,
            &input,
            Some(&SessionHandoff {
                markdown: "RESUME-FROM-HERE",
                path: "~/.kleiber/handoffs/p1/t1-failover-7.md",
            }),
        )
        .unwrap();
        assert_eq!(record.status, SessionStatus::Running);

        let reopened = prepare_task_launch(
            &ctx,
            &LaunchTaskInput {
                resume: true,
                ..input
            },
        )
        .unwrap();
        assert!(reopened.resume);
        assert!(!reopened
            .context_pack
            .prompt_markdown
            .contains("RESUME-FROM-HERE"));
    }

    #[test]
    fn a_provider_without_a_launch_adapter_is_skipped_or_explained_never_opaque() {
        let (projects, tasks, memory, sessions, logs, resolver, mut providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-t1".into()),
                output_summary: String::new(),
                raw_lines: vec![],
            });
        let mut codex = providers[0].clone();
        codex.id = "codex".into();
        codex.display_name = "Codex CLI".into();
        codex.kind = ProviderKind::CodexCli;
        codex.available_quota_pct = 100;
        providers
            .iter_mut()
            .for_each(|p| p.available_quota_pct = 30);
        providers.push(codex);
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };
        let mut input = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Conductor,
            required_capabilities: vec![],
            provider_override: None,
            initial_message: None,
            resume: false,
        };

        let plan = prepare_task_launch(&ctx, &input).unwrap();
        assert_ne!(plan.recommendation.provider_id, "codex");

        input.provider_override = Some("codex".into());
        let err = prepare_task_launch(&ctx, &input).unwrap_err();
        assert!(err.contains("Codex CLI"), "{err}");
        assert!(err.contains("no launch adapter"), "{err}");

        let only_codex: Vec<ProviderProfile> = providers
            .iter()
            .filter(|p| p.id == "codex")
            .cloned()
            .collect();
        let ctx = SessionUseCaseContext {
            providers: &only_codex,
            ..ctx
        };
        input.provider_override = None;
        let err = prepare_task_launch(&ctx, &input).unwrap_err();
        assert!(
            err.contains("Claude Code, Antigravity or Codex CLI"),
            "{err}"
        );
    }

    #[test]
    fn detects_rate_limit_in_orchestrator_output_and_handles_invalid_override() {
        let (projects, tasks, memory, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Failed,
                exit_code: Some(1),
                tmux_session: None,
                output_summary: "You've hit your 5-hour limit reached".into(),
                raw_lines: vec!["Error: usage limit exceeded".into()],
            });
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        let bad_override = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Orchestrator,
            required_capabilities: vec![],
            provider_override: Some("unknown-provider".into()),
            initial_message: None,
            resume: false,
        };
        assert!(prepare_task_launch(&ctx, &bad_override).is_err());

        let valid = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Orchestrator,
            required_capabilities: vec!["design".into()],
            provider_override: None,
            initial_message: None,
            resume: false,
        };
        let record = launch_task_session(&ctx, &valid).unwrap();
        assert_eq!(record.status, SessionStatus::RateLimited);
        assert_eq!(record.allowed_mcps, vec!["design-canvas"]);
        assert!(record.finished_at_unix.is_some());
    }

    #[test]
    fn allows_two_concurrent_conductor_sessions_in_same_project_and_enforces_rules() {
        let (projects, tasks, memory, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-live".into()),
                output_summary: "Active in tmux".into(),
                raw_lines: vec!["started".into()],
            });
        tasks
            .save(
                &Task::new(NewTaskInput {
                    id: "t2".into(),
                    project_id: "p1".into(),
                    external_code: Some("f3".into()),
                    title: "Second concurrent task".into(),
                    description: "Work in parallel".into(),
                    status: KanbanStatus::Todo,
                    priority: TaskPriority::Medium,
                    complexity: TaskComplexity::Standard,
                    verification_command: Some("sh .gate".into()),
                    depends_on: vec![],
                    blocked_by: None,
                })
                .unwrap(),
            )
            .unwrap();
        tasks
            .save(
                &Task::new(NewTaskInput {
                    id: "t3".into(),
                    project_id: "p1".into(),
                    external_code: Some("f4".into()),
                    title: "Third task".into(),
                    description: "Autonomous attempt".into(),
                    status: KanbanStatus::Todo,
                    priority: TaskPriority::Low,
                    complexity: TaskComplexity::Light,
                    verification_command: None,
                    depends_on: vec![],
                    blocked_by: None,
                })
                .unwrap(),
            )
            .unwrap();

        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: true,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        // Launch two Conductor sessions on different tasks of the same project.
        let s1 = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("claude-personal".into()),
                initial_message: None,
                resume: false,
            },
        )
        .unwrap();
        let s2 = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t2".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: Some("antigravity".into()),
                initial_message: None,
                resume: false,
            },
        )
        .unwrap();
        assert_eq!(s1.status, SessionStatus::Running);
        assert_eq!(s2.status, SessionStatus::Running);
        assert_ne!(s1.id, s2.id);

        // Second launch for a task that already has a Running session is rejected.
        let dup_task = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: None,
                initial_message: None,
                resume: false,
            },
        );
        assert!(dup_task.unwrap_err().contains("t1"));

        // Orchestrator cannot start while Conductor sessions are running in the project.
        let orch_blocked = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t3".into(),
                mode: ExecutionMode::Orchestrator,
                required_capabilities: vec![],
                provider_override: None,
                initial_message: None,
                resume: false,
            },
        );
        assert!(orch_blocked.unwrap_err().contains("Orchestrator"));

        // Selective reconciliation: when only s1's tmux dies, s2 stays Running.
        let mut s1_rec = sessions.find_by_id(&s1.id).unwrap().unwrap();
        s1_rec.tmux_session = Some("kleiber-s1-dead".into());
        sessions.save(&s1_rec).unwrap();
        let mut s2_rec = sessions.find_by_id(&s2.id).unwrap().unwrap();
        s2_rec.tmux_session = Some("kleiber-s2-alive".into());
        sessions.save(&s2_rec).unwrap();

        struct SelectiveProbe;
        impl SessionLivenessProbe for SelectiveProbe {
            fn is_tmux_session_alive(&self, tmux_session: &str) -> bool {
                tmux_session == "kleiber-s2-alive"
            }
        }
        let reconciled = reconcile_live_sessions(&sessions, &SelectiveProbe, Some("p1")).unwrap();
        let r1 = reconciled.iter().find(|s| s.id == s1.id).unwrap();
        let r2 = reconciled.iter().find(|s| s.id == s2.id).unwrap();
        assert_eq!(r1.status, SessionStatus::Completed);
        assert_eq!(r2.status, SessionStatus::Running);

        // Direction 2: when an Orchestrator session is Running, nothing else can start.
        let mut r2_done = r2.clone();
        r2_done.status = SessionStatus::Completed;
        sessions.save(&r2_done).unwrap();

        let mut running_orch = r1.clone();
        running_orch.id = "s-orch-live".into();
        running_orch.task_id = "t3".into();
        running_orch.mode = ExecutionMode::Orchestrator;
        running_orch.status = SessionStatus::Running;
        running_orch.tmux_session = None;
        sessions.save(&running_orch).unwrap();

        let blocked_cond = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: None,
                initial_message: None,
                resume: false,
            },
        );
        assert!(blocked_cond.unwrap_err().contains("Orchestrator"));
    }

    struct MissingFolder;
    impl MemoryStore for MissingFolder {
        fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn save_memory(&self, _: &str, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
            unreachable!()
        }
        fn workspace_exists(&self, _: &str) -> bool {
            false
        }
    }

    #[test]
    fn refuses_to_launch_when_the_project_folder_is_gone() {
        let (projects, tasks, _memory, sessions, logs, _resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: None,
                output_summary: String::new(),
                raw_lines: vec![],
            });
        let runner = SingleResolver(RecordingRunner(Mutex::new(vec![])));
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &MissingFolder,
            sessions: &sessions,
            logs: &logs,
            runners: &runner,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };
        let input = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Conductor,
            required_capabilities: vec![],
            provider_override: None,
            initial_message: None,
            resume: false,
        };
        let preview = prepare_task_launch(&ctx, &input).unwrap_err();
        assert!(preview.contains("~/Projects/kleiber"));
        assert!(preview.contains("does not exist"));
        assert_eq!(launch_task_session(&ctx, &input).unwrap_err(), preview);
        assert!(runner.0 .0.lock().unwrap().is_empty());
        assert_ne!(
            tasks.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );
    }

    struct FakeWorktrees(Mutex<Vec<(String, String)>>);
    impl WorktreeManager for FakeWorktrees {
        fn ensure_worktree(
            &self,
            repo_path: &str,
            plan: &crate::domain::worktree::WorktreePlan,
        ) -> Result<String, String> {
            self.0
                .lock()
                .unwrap()
                .push((repo_path.to_string(), plan.branch.clone()));
            Ok(format!("/wt/{}", plan.relative_dir))
        }
        fn status(
            &self,
            _: &str,
            _: &str,
            _: &str,
        ) -> Result<crate::domain::worktree::WorktreeStatus, String> {
            unreachable!()
        }
        fn fast_forward(&self, _: &str, _: &str) -> Result<bool, String> {
            unreachable!()
        }
        fn remove(&self, _: &str, _: &str, _: Option<&str>) -> Result<(), String> {
            unreachable!()
        }
    }

    struct RecordingRunner(Mutex<Vec<SessionRequest>>);
    impl AgentRunner for RecordingRunner {
        fn provider_kind(&self) -> ProviderKind {
            ProviderKind::ClaudeCli
        }
        fn build_command(&self, request: &SessionRequest) -> Result<AgentCommandSpec, String> {
            Ok(AgentCommandSpec {
                program: "claude".into(),
                args: vec![],
                env: vec![],
                working_dir: request.working_dir.clone(),
                command_preview: "claude".into(),
            })
        }
        fn launch_session(&self, request: &SessionRequest) -> Result<SessionOutcome, String> {
            self.0.lock().unwrap().push(request.clone());
            Ok(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some(format!("kleiber-{}", request.session_id)),
                output_summary: "live".into(),
                raw_lines: vec![],
            })
        }
    }
    struct SingleResolver(RecordingRunner);
    impl RunnerResolver for SingleResolver {
        fn resolve(&self, _: &ProviderKind) -> Result<&dyn AgentRunner, String> {
            Ok(&self.0)
        }
    }

    #[test]
    fn isolates_a_concurrent_session_in_a_git_worktree_and_runs_the_agent_there() {
        let (projects, tasks, memory, sessions, logs, _resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: None,
                output_summary: String::new(),
                raw_lines: vec![],
            });
        let mut second = tasks.find_by_id("t1").unwrap().unwrap().clone();
        second = Task::new(NewTaskInput {
            id: "t2".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Parallel".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: second.priority(),
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        tasks.save(&second).unwrap();
        projects
            .save(
                &Project::new(
                    "notes",
                    "Notes",
                    "~/Documents/notes",
                    ProjectKind::NonCodeWorkspace,
                    ProjectPhase::Active,
                )
                .unwrap(),
            )
            .unwrap();
        for id in ["n1", "n2"] {
            tasks
                .save(
                    &Task::new(NewTaskInput {
                        id: id.into(),
                        project_id: "notes".into(),
                        external_code: None,
                        title: id.into(),
                        description: String::new(),
                        status: KanbanStatus::Todo,
                        priority: TaskPriority::Low,
                        complexity: TaskComplexity::Light,
                        verification_command: None,
                        depends_on: vec![],
                        blocked_by: None,
                    })
                    .unwrap(),
                )
                .unwrap();
        }

        let runner = SingleResolver(RecordingRunner(Mutex::new(vec![])));
        let worktrees = FakeWorktrees(Mutex::new(vec![]));
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &runner,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: Some(&worktrees),
            attachments: None,
            permission_mode: Default::default(),
        };
        let launch = |task_id: &str, mode| {
            launch_task_session(
                &ctx,
                &LaunchTaskInput {
                    task_id: task_id.into(),
                    mode,
                    required_capabilities: vec![],
                    provider_override: None,
                    initial_message: None,
                    resume: false,
                },
            )
        };

        // A single session uses the main working tree without worktree overhead.
        let first = launch("t1", ExecutionMode::Conductor).unwrap();
        assert_eq!(first.worktree_path, None);
        assert!(worktrees.0.lock().unwrap().is_empty());

        // A concurrent Orchestrator session no longer collides: it gets its own worktree.
        let isolated = launch("t2", ExecutionMode::Orchestrator).unwrap();
        assert_eq!(isolated.worktree_path.as_deref(), Some("/wt/p1/t2"));
        assert_eq!(
            worktrees.0.lock().unwrap().as_slice(),
            &[("~/Projects/kleiber".to_string(), "kleiber/t2".to_string())]
        );
        let requests = runner.0 .0.lock().unwrap().clone();
        assert_eq!(requests[1].working_dir, "/wt/p1/t2");
        assert!(requests[1].context_pack_md.contains("kleiber/t2"));
        let logged = read_session_logs(&logs, &isolated.id, 5).unwrap();
        assert!(logged[0].message.contains("/wt/p1/t2"));

        // Non-code workspaces never use worktrees and keep Orchestrator exclusivity.
        launch("n1", ExecutionMode::Conductor).unwrap();
        let err = launch("n2", ExecutionMode::Orchestrator).unwrap_err();
        assert!(err.contains("Orchestrator"));
        assert_eq!(worktrees.0.lock().unwrap().len(), 1);
    }

    struct BrokenWorktrees;
    impl WorktreeManager for BrokenWorktrees {
        fn ensure_worktree(
            &self,
            _: &str,
            _: &crate::domain::worktree::WorktreePlan,
        ) -> Result<String, String> {
            Err("fatal: not a git repository".into())
        }
        fn status(
            &self,
            _: &str,
            _: &str,
            _: &str,
        ) -> Result<crate::domain::worktree::WorktreeStatus, String> {
            unreachable!()
        }
        fn fast_forward(&self, _: &str, _: &str) -> Result<bool, String> {
            unreachable!()
        }
        fn remove(&self, _: &str, _: &str, _: Option<&str>) -> Result<(), String> {
            unreachable!()
        }
    }

    #[test]
    fn falls_back_to_the_shared_tree_rules_when_a_worktree_cannot_be_created() {
        let (projects, tasks, memory, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-live".into()),
                output_summary: "live".into(),
                raw_lines: vec![],
            });
        for id in ["t2", "t3"] {
            tasks
                .save(
                    &Task::new(NewTaskInput {
                        id: id.into(),
                        project_id: "p1".into(),
                        external_code: None,
                        title: id.into(),
                        description: String::new(),
                        status: KanbanStatus::Todo,
                        priority: TaskPriority::Low,
                        complexity: TaskComplexity::Light,
                        verification_command: None,
                        depends_on: vec![],
                        blocked_by: None,
                    })
                    .unwrap(),
                )
                .unwrap();
        }
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: Some(&BrokenWorktrees),
            attachments: None,
            permission_mode: Default::default(),
        };
        let launch = |task_id: &str, mode| {
            launch_task_session(
                &ctx,
                &LaunchTaskInput {
                    task_id: task_id.into(),
                    mode,
                    required_capabilities: vec![],
                    provider_override: None,
                    initial_message: None,
                    resume: false,
                },
            )
        };
        launch("t1", ExecutionMode::Conductor).unwrap();
        // Conductor sessions may still share the tree, with the reason logged.
        let shared = launch("t2", ExecutionMode::Conductor).unwrap();
        assert_eq!(shared.worktree_path, None);
        let logged = read_session_logs(&logs, &shared.id, 5).unwrap();
        assert!(logged
            .iter()
            .any(|e| e.message.contains("not a git repository")));
        // Orchestrator exclusivity applies again without isolation.
        let err = launch("t3", ExecutionMode::Orchestrator).unwrap_err();
        assert!(err.contains("Orchestrator"));
        assert!(err.contains("not a git repository"));
    }

    #[test]
    fn detached_session_tracker_emits_needs_input_and_exit_only_for_detached_sessions() {
        let (_projects, _tasks, _memory, sessions, _logs, _resolver, _providers, _mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: None,
                output_summary: String::new(),
                raw_lines: vec![],
            });

        let make_rec = |id: &str, task_id: &str, tmux: &str| SessionRecord {
            id: id.into(),
            project_id: "p1".into(),
            task_id: task_id.into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "opus".into(),
            effort: crate::domain::routing::ModelEffort::High,
            mode: ExecutionMode::Conductor,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 0,
            rtk_enabled: true,
            log_path: format!("{id}.jsonl"),
            tmux_session: Some(tmux.into()),
            command_preview: "claude".into(),
            started_at_unix: 100,
            finished_at_unix: None,
            exit_code: None,
            output_summary: String::new(),
            worktree_path: None,
        };

        sessions
            .save(&make_rec("s1", "t1", "kleiber-attached"))
            .unwrap();
        sessions
            .save(&make_rec("s2", "t2", "kleiber-detached-prompt"))
            .unwrap();
        sessions
            .save(&make_rec("s3", "t3", "kleiber-detached-dead"))
            .unwrap();

        struct FakeProbe {
            dead: HashSet<String>,
            panes: HashMap<String, String>,
        }
        impl SessionLivenessProbe for FakeProbe {
            fn is_tmux_session_alive(&self, tmux_session: &str) -> bool {
                !self.dead.contains(tmux_session)
            }
            fn capture_tmux_pane(&self, tmux_session: &str) -> Result<String, String> {
                Ok(self.panes.get(tmux_session).cloned().unwrap_or_default())
            }
        }

        let probe = FakeProbe {
            dead: HashSet::from(["kleiber-detached-dead".to_string()]),
            panes: HashMap::from([
                (
                    "kleiber-attached".to_string(),
                    "Do you want to proceed? Allow once".to_string(),
                ),
                (
                    "kleiber-detached-prompt".to_string(),
                    "Editing file...\nDo you want to proceed? (Allow once)".to_string(),
                ),
            ]),
        };

        let mut tracker = DetachedSessionTracker::default();
        let events = tracker
            .poll(&sessions, &probe, |k| k == "kleiber-attached", 1000)
            .unwrap();
        assert_eq!(
            events,
            vec![
                DetachedSessionEvent::NeedsInput {
                    tmux_session: "kleiber-detached-prompt".into(),
                    reason: "Permission approval required".into(),
                },
                DetachedSessionEvent::Exited {
                    tmux_session: "kleiber-detached-dead".into(),
                },
            ]
        );

        // Polling again with unchanged output emits nothing (no duplicate spam).
        let repeat = tracker
            .poll(&sessions, &probe, |k| k == "kleiber-attached", 1005)
            .unwrap();
        assert!(repeat.is_empty());
    }

    #[test]
    fn reconciling_closes_sessions_whose_agent_exited_inside_a_kept_tmux_pane() {
        let (projects, tasks, memory, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-t1".into()),
                output_summary: String::new(),
                raw_lines: vec![],
            });
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };
        let input = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Conductor,
            required_capabilities: vec![],
            provider_override: None,
            initial_message: None,
            resume: false,
        };
        launch_task_session(&ctx, &input).unwrap();

        // `remain-on-exit` keeps the tmux session alive after the agent CLI quits.
        struct DeadPane;
        impl SessionLivenessProbe for DeadPane {
            fn is_tmux_session_alive(&self, _: &str) -> bool {
                true
            }
            fn is_tmux_pane_dead(&self, _: &str) -> bool {
                true
            }
            fn capture_tmux_pane(&self, _: &str) -> Result<String, String> {
                Ok("No conversation found to continue\n\n\nPane is dead (status 1, Sat Dec 19 15:33:11 2026)\n".into())
            }
        }
        let reconciled = reconcile_live_sessions(&sessions, &DeadPane, Some("p1")).unwrap();
        assert_eq!(reconciled[0].status, SessionStatus::Completed);
        assert!(reconciled[0].finished_at_unix.is_some());
        assert_eq!(
            reconciled[0].output_summary,
            "The agent exited: No conversation found to continue. Start a new session when ready."
        );
        // The task can be started again instead of staying stuck on a dead terminal.
        assert!(launch_task_session(&ctx, &input).is_ok());

        // A live pane is left alone.
        struct LivePane;
        impl SessionLivenessProbe for LivePane {
            fn is_tmux_session_alive(&self, _: &str) -> bool {
                true
            }
        }
        let after = reconcile_live_sessions(&sessions, &LivePane, Some("p1")).unwrap();
        let statuses: Vec<SessionStatus> = after.iter().map(|s| s.status).collect();
        assert_eq!(statuses.len(), 2);
        assert!(statuses.contains(&SessionStatus::Running));
        assert!(statuses.contains(&SessionStatus::Completed));
    }

    #[test]
    fn resume_without_any_previous_session_starts_fresh() {
        let (projects, tasks, memory, sessions, logs, resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-t1".into()),
                output_summary: String::new(),
                raw_lines: vec![],
            });
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };
        let plan = prepare_task_launch(
            &ctx,
            &LaunchTaskInput {
                task_id: "t1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: None,
                initial_message: None,
                resume: true,
            },
        )
        .unwrap();
        assert!(!plan.resume);
    }

    type ResumeRun = (
        SessionRecord,
        Vec<(bool, Option<String>)>,
        Vec<SessionLogEntry>,
    );

    /// Resumes t1 after a finished Claude session; `saved_conversation` is what the CLI reports.
    fn resume_after_claude_session(saved_conversation: bool) -> ResumeRun {
        let (projects, tasks, memory, sessions, logs, _resolver, providers, mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-resumed".into()),
                output_summary: "Resumed".into(),
                raw_lines: vec![],
            });

        // Save a completed historical Claude session while Antigravity has higher quota (95% vs 85%).
        sessions
            .save(&SessionRecord {
                id: "sess-old-claude".into(),
                project_id: "p1".into(),
                task_id: "t1".into(),
                provider_id: "claude-personal".into(),
                provider_name: "Claude Code".into(),
                provider_kind: ProviderKind::ClaudeCli,
                model: "sonnet".into(),
                effort: crate::domain::routing::ModelEffort::Medium,
                mode: ExecutionMode::Conductor,
                status: SessionStatus::Completed,
                allowed_mcps: vec![],
                estimated_mcp_tokens_saved: 38_000,
                rtk_enabled: false,
                log_path: "sess-old-claude.jsonl".into(),
                tmux_session: Some("kleiber-old".into()),
                command_preview: "claude".into(),
                started_at_unix: 100,
                finished_at_unix: Some(200),
                exit_code: Some(0),
                output_summary: "Previous tmux session ended.".into(),
                worktree_path: None,
            })
            .unwrap();

        struct RecordingRunner(Mutex<Vec<(bool, Option<String>)>>, bool);
        impl AgentRunner for RecordingRunner {
            fn provider_kind(&self) -> ProviderKind {
                ProviderKind::ClaudeCli
            }
            fn has_saved_conversation(&self, working_dir: &str, _: Option<&str>) -> bool {
                assert_eq!(working_dir, "~/Projects/kleiber");
                self.1
            }
            fn build_command(&self, req: &SessionRequest) -> Result<AgentCommandSpec, String> {
                Ok(AgentCommandSpec {
                    program: "claude".into(),
                    args: if req.resume {
                        vec!["--continue".into()]
                    } else {
                        vec![]
                    },
                    env: vec![],
                    working_dir: req.working_dir.clone(),
                    command_preview: if req.resume {
                        "claude --continue".into()
                    } else {
                        "claude".into()
                    },
                })
            }
            fn launch_session(&self, req: &SessionRequest) -> Result<SessionOutcome, String> {
                self.0
                    .lock()
                    .unwrap()
                    .push((req.resume, req.resume_message.clone()));
                Ok(SessionOutcome {
                    status: SessionStatus::Running,
                    exit_code: None,
                    tmux_session: Some("kleiber-resumed".into()),
                    output_summary: "Resumed".into(),
                    raw_lines: vec!["Resumed tmux session".into()],
                })
            }
        }
        struct RecordingResolver(RecordingRunner);
        impl RunnerResolver for RecordingResolver {
            fn resolve(&self, _: &ProviderKind) -> Result<&dyn AgentRunner, String> {
                Ok(&self.0)
            }
        }

        let resolver =
            RecordingResolver(RecordingRunner(Mutex::new(Vec::new()), saved_conversation));
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        let resumed = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: None,
                initial_message: Some("Continue where we stopped".into()),
                resume: true,
            },
        )
        .unwrap();

        let launches = resolver.0 .0.lock().unwrap().clone();
        let entries = logs.read_recent(&resumed.id, 10).unwrap();
        (resumed, launches, entries)
    }

    #[test]
    fn resumes_previous_session_reusing_its_provider_and_setting_resume_flag() {
        let (resumed, launches, entries) = resume_after_claude_session(true);
        assert_eq!(resumed.provider_id, "claude-personal");
        assert!(resumed.command_preview.contains("--continue"));
        assert_eq!(
            launches,
            vec![(true, Some("Continue where we stopped".to_string()))]
        );
        assert!(entries[0].message.starts_with("Resuming "));
    }

    #[test]
    fn resume_starts_a_fresh_session_when_the_cli_has_no_saved_conversation() {
        let (resumed, launches, entries) = resume_after_claude_session(false);
        // Same provider, but a fresh conversation instead of a `--continue` that exits at once.
        assert_eq!(resumed.provider_id, "claude-personal");
        assert!(!resumed.command_preview.contains("--continue"));
        assert_eq!(
            launches,
            vec![(false, Some("Continue where we stopped".to_string()))]
        );
        assert!(entries[0].message.starts_with("Launching "));
        assert!(
            entries
                .iter()
                .any(|e| e.message.contains("No saved conversation")),
            "{entries:?}"
        );
    }

    #[test]
    fn enables_project_scoped_mcp_only_for_matching_project_and_records_allowed_mcps() {
        let (projects, tasks, memory, sessions, logs, _, providers, mut mcps) =
            setup_fixture(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-mcp".into()),
                output_summary: "Active".into(),
                raw_lines: vec![],
            });

        projects
            .save(
                &Project::new(
                    "p-other",
                    "Other Workspace",
                    "~/Projects/other",
                    ProjectKind::GitRepository,
                    ProjectPhase::Active,
                )
                .unwrap(),
            )
            .unwrap();
        tasks
            .save(
                &Task::new(NewTaskInput {
                    id: "t-other".into(),
                    project_id: "p-other".into(),
                    external_code: None,
                    title: "Unrelated task".into(),
                    description: "Should not receive project-scoped MCP".into(),
                    status: KanbanStatus::Todo,
                    priority: TaskPriority::Medium,
                    complexity: TaskComplexity::Standard,
                    verification_command: None,
                    depends_on: vec![],
                    blocked_by: None,
                })
                .unwrap(),
            )
            .unwrap();

        let tracker_spec = McpServerSpec {
            name: "acme-tracker".into(),
            capabilities: vec!["tracker".into()],
            estimated_schema_tokens: 12_000,
            projects: vec!["p1".into()],
            command: Some("~/.local/bin/uvx".into()),
            args: vec!["mcp-tracker".into()],
            env_file: Some("~/.config/kleiber/tracker.env".into()),
        };
        mcps.push(tracker_spec.clone());

        struct CaptureMcpRunner(Mutex<Vec<(Vec<String>, Vec<McpServerSpec>)>>);
        impl AgentRunner for CaptureMcpRunner {
            fn provider_kind(&self) -> ProviderKind {
                ProviderKind::ClaudeCli
            }
            fn build_command(&self, req: &SessionRequest) -> Result<AgentCommandSpec, String> {
                Ok(AgentCommandSpec {
                    program: "claude".into(),
                    args: vec![],
                    env: vec![],
                    working_dir: req.working_dir.clone(),
                    command_preview: format!("claude mcps={:?}", req.allowed_mcps),
                })
            }
            fn launch_session(&self, req: &SessionRequest) -> Result<SessionOutcome, String> {
                self.0
                    .lock()
                    .unwrap()
                    .push((req.allowed_mcps.clone(), req.mcp_servers.clone()));
                Ok(SessionOutcome {
                    status: SessionStatus::Running,
                    exit_code: None,
                    tmux_session: Some(format!("kleiber-{}", req.session_id)),
                    output_summary: "Active".into(),
                    raw_lines: vec![],
                })
            }
        }
        struct CaptureResolver(CaptureMcpRunner);
        impl RunnerResolver for CaptureResolver {
            fn resolve(&self, _: &ProviderKind) -> Result<&dyn AgentRunner, String> {
                Ok(&self.0)
            }
        }

        let resolver = CaptureResolver(CaptureMcpRunner(Mutex::new(Vec::new())));
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &logs,
            runners: &resolver,
            providers: &providers,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: false,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        // Matching project receives the project-scoped server automatically without capability flags.
        let matched = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: None,
                initial_message: None,
                resume: false,
            },
        )
        .unwrap();
        assert_eq!(matched.allowed_mcps, vec!["acme-tracker"]);
        assert_eq!(matched.estimated_mcp_tokens_saved, 38_000);

        // Other project receives 0 MCPs and counts acme-tracker in token savings.
        let other = launch_task_session(
            &ctx,
            &LaunchTaskInput {
                task_id: "t-other".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: None,
                initial_message: None,
                resume: false,
            },
        )
        .unwrap();
        assert!(other.allowed_mcps.is_empty());
        assert_eq!(other.estimated_mcp_tokens_saved, 50_000);

        let captured = resolver.0 .0.lock().unwrap().clone();
        assert_eq!(captured.len(), 2);
        assert_eq!(captured[0].0, vec!["acme-tracker"]);
        assert_eq!(captured[0].1, vec![tracker_spec]);
        assert!(captured[1].0.is_empty());
        assert!(captured[1].1.is_empty());
    }
}
