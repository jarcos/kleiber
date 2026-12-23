//! Application use cases for the conversational Project Lead:
//! - Reading & saving the project's single live `lead-thread.md`
//! - Sending messages to the Lead with automatic provider failover
//! - Spawning isolated fresh-context subagent terminals directly from Lead replies
//! - Syncing subagent terminal events (gate pass/fail, needs input, failover, done) back into the Lead thread

use serde::{Deserialize, Serialize};

use crate::application::attachments::create_task_with_attachments;
use crate::application::kanban::{create_task, read_project_memory};
use crate::application::ports::{
    AttachmentStore, Clock, LeadThreadStore, ManualSessionController, QuotaRepository, TaskCloser,
    TriageRunner,
};
use crate::application::quota::{
    profiles_with_live_quotas, record_launch_quota, set_provider_quota,
};
use crate::application::sessions::{
    launch_isolated_task_session, LaunchTaskInput, SessionUseCaseContext,
};
use crate::application::worktrees::WorktreeRelease;
use crate::domain::lead::{
    parse_lead_output, parse_structured_lead_output, LeadMessage, LeadMessageRole,
    LeadPromptBuilder, LeadThread,
};
use crate::domain::project::Project;
use crate::domain::routing::{
    ModelEffort, ModelRecommendation, ProviderProfile, RoutingPolicy, TaskComplexity,
};
use crate::domain::session::{detect_rate_limit, SessionRecord, SessionStatus};
use crate::domain::task::{KanbanStatus, NewTaskInput, Task};

/// Dependencies for Project Lead use cases.
pub struct LeadUseCaseContext<'a> {
    pub session: SessionUseCaseContext<'a>,
    pub quotas: &'a dyn QuotaRepository,
    pub triage_runner: &'a dyn TriageRunner,
    pub lead_store: &'a dyn LeadThreadStore,
    pub manual: &'a dyn ManualSessionController,
    pub attachments: &'a dyn AttachmentStore,
    pub clock: &'a dyn Clock,
    pub closer: &'a dyn TaskCloser,
}

/// Request from the UI to send one message to a project's live Lead thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadMessageRequest {
    pub project_id: String,
    pub message: String,
    #[serde(default)]
    pub provider_override: Option<String>,
    #[serde(default)]
    pub attachment_paths: Vec<String>,
}

/// Result of one Project Lead conversational turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadTurnResponse {
    pub thread: LeadThread,
    pub provider_id: String,
    pub provider_name: String,
    pub model: String,
    pub failover_notice: Option<String>,
    pub spawned_sessions: Vec<SessionRecord>,
    #[serde(default)]
    pub spawn_errors: Vec<String>,
    /// Replies to subagents and task closures the Lead asked for that could not be carried out.
    #[serde(default)]
    pub action_errors: Vec<String>,
    /// Worktrees released because the Lead closed their tasks.
    #[serde(default)]
    pub worktree_releases: Vec<WorktreeRelease>,
}

/// Result of explicitly failing over a project's Lead to another provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadFailoverResult {
    pub thread: LeadThread,
    pub previous_provider_name: Option<String>,
    pub provider_id: String,
    pub provider_name: String,
    pub model: String,
}

/// Loads the project's single live Lead thread from local Markdown (or an empty thread if new).
pub fn read_lead_thread(
    store: &dyn LeadThreadStore,
    project_id: &str,
) -> Result<LeadThread, String> {
    let path = store.thread_path_for(project_id);
    match store.read_thread(project_id)? {
        Some(raw) => Ok(LeadThread::from_markdown(project_id, &path, &raw)),
        None => Ok(LeadThread::empty(project_id, &path)),
    }
}

/// Applies `change` to the thread as it is on disk right now and returns the result.
fn update_lead_thread(
    store: &dyn LeadThreadStore,
    project_id: &str,
    mut change: impl FnMut(&mut LeadThread),
) -> Result<LeadThread, String> {
    let path = store.thread_path_for(project_id);
    let mut updated = LeadThread::empty(project_id, &path);
    store.update_thread(project_id, &mut |raw| {
        if let Some(raw) = raw {
            updated = LeadThread::from_markdown(project_id, &path, &raw);
        }
        change(&mut updated);
        updated.raw_markdown.clone()
    })?;
    Ok(updated)
}

/// True when a CLI printed its usage limit instead of answering. A reply that follows the JSON
/// contract is an answer, even when it talks about limits.
fn is_rate_limited_reply(output: &str) -> bool {
    parse_structured_lead_output(output).is_none() && detect_rate_limit(output)
}

/// Persists manual edits made by the operator to `lead-thread.md` and returns the parsed thread.
pub fn save_lead_thread_markdown(
    store: &dyn LeadThreadStore,
    project_id: &str,
    markdown: &str,
) -> Result<LeadThread, String> {
    let path = store.write_thread(project_id, markdown)?;
    Ok(LeadThread::from_markdown(project_id, &path, markdown))
}

/// Records a subagent status update directly into the project's main Lead thread so both the
/// operator and the Lead stay in sync across all isolated terminals.
#[allow(clippy::too_many_arguments)]
pub fn append_subagent_event(
    store: &dyn LeadThreadStore,
    project_id: &str,
    task_id: &str,
    session_id: Option<&str>,
    provider_name: Option<&str>,
    model: Option<&str>,
    text: &str,
    now_unix: u64,
) -> Result<LeadThread, String> {
    let clean = text.trim();
    if clean.is_empty() {
        return read_lead_thread(store, project_id);
    }
    update_lead_thread(store, project_id, |thread| {
        thread.push_message(LeadMessage {
            id: format!("sub-{task_id}-{now_unix}-{}", thread.messages.len()),
            role: LeadMessageRole::SubagentEvent,
            timestamp_unix: now_unix,
            provider_name: provider_name.map(str::to_string),
            model: model.map(str::to_string),
            text: clean.to_string(),
            spawned_task_ids: Vec::new(),
            task_id: Some(task_id.to_string()),
            session_id: session_id.map(str::to_string),
        });
    })
}

/// Builds a plain message with no task or session attached.
fn message(
    id_prefix: &str,
    role: LeadMessageRole,
    now: u64,
    position: usize,
    author: Option<&ModelRecommendation>,
    text: &str,
) -> LeadMessage {
    LeadMessage {
        id: format!("{id_prefix}-{now}-{position}"),
        role,
        timestamp_unix: now,
        provider_name: author.map(|r| r.provider_name.clone()),
        model: author.map(|r| r.model.clone()),
        text: text.to_string(),
        spawned_task_ids: Vec::new(),
        task_id: None,
        session_id: None,
    }
}

fn select_lead_provider(
    profiles: &[ProviderProfile],
    runner: &dyn TriageRunner,
    preferred_id: Option<&str>,
    exclude_id: Option<&str>,
) -> Result<(ModelRecommendation, Option<String>), String> {
    let capable: Vec<ProviderProfile> = profiles
        .iter()
        .filter(|p| p.enabled && runner.supports(&p.kind))
        .filter(|p| exclude_id.map(|ex| p.id != ex).unwrap_or(true))
        .cloned()
        .collect();
    if capable.is_empty() {
        return Err(
            "No enabled provider with a CLI runner is available for Project Lead. Enable Claude Code, Antigravity, or Codex CLI in Settings."
                .to_string(),
        );
    }

    if let Some(pid) = preferred_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(p) = capable
            .iter()
            .find(|p| p.id == pid && p.available_quota_pct > 0)
        {
            return Ok((
                ModelRecommendation {
                    provider_id: p.id.clone(),
                    provider_name: p.display_name.clone(),
                    provider_kind: p.kind.clone(),
                    model: p.models.standard.clone(),
                    effort: ModelEffort::Medium,
                    reason: "Active Project Lead provider".to_string(),
                },
                None,
            ));
        }
        let rec = RoutingPolicy::recommend(TaskComplexity::Standard, &capable)
            .map_err(|e| e.to_string())?;
        let prev_name = profiles
            .iter()
            .find(|p| p.id == pid)
            .map(|p| p.display_name.as_str())
            .unwrap_or(pid);
        let notice = format!(
            "Auto-failover: Lead switched from {} to {} ({}) using local Markdown memory.",
            prev_name, rec.provider_name, rec.model
        );
        return Ok((rec, Some(notice)));
    }

    let rec =
        RoutingPolicy::recommend(TaskComplexity::Standard, &capable).map_err(|e| e.to_string())?;
    Ok((rec, None))
}

/// Switches a project's Lead to another provider while keeping all local Markdown memory intact.
pub fn failover_lead(
    ctx: &LeadUseCaseContext<'_>,
    project_id: &str,
    target_provider_id: Option<&str>,
) -> Result<LeadFailoverResult, String> {
    ctx.session
        .projects
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;

    let thread = read_lead_thread(ctx.lead_store, project_id)?;
    let profiles = profiles_with_live_quotas(ctx.quotas, ctx.session.providers)?;
    let previous_id = thread.active_provider_id.clone();
    let previous_name = previous_id.as_deref().and_then(|id| {
        profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.display_name.clone())
    });

    let (rec, _) = match target_provider_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(target) => select_lead_provider(&profiles, ctx.triage_runner, Some(target), None)?,
        None => select_lead_provider(&profiles, ctx.triage_runner, None, previous_id.as_deref())?,
    };

    let now = ctx.clock.now_unix();
    let notice = match &previous_name {
        Some(prev) => format!(
            "Lead switched from {prev} to {} ({}) — loaded local MEMORY.md & lead-thread.md.",
            rec.provider_name, rec.model
        ),
        None => format!(
            "Lead active on {} ({}) — loaded local MEMORY.md & lead-thread.md.",
            rec.provider_name, rec.model
        ),
    };
    let thread = update_lead_thread(ctx.lead_store, project_id, |thread| {
        thread.set_active_provider(Some(rec.provider_id.clone()));
        let position = thread.messages.len();
        thread.push_message(message(
            "sys-failover",
            LeadMessageRole::System,
            now,
            position,
            Some(&rec),
            &notice,
        ));
    })?;

    Ok(LeadFailoverResult {
        thread,
        previous_provider_name: previous_name,
        provider_id: rec.provider_id,
        provider_name: rec.provider_name,
        model: rec.model,
    })
}

/// Runs one conversational turn with the Project Lead:
/// - Reads local Markdown memory (`MEMORY.md`, `AGENTS.md`, `lead-thread.md`)
/// - Auto-fails over to a backup provider on quota exhaustion or rate limit
/// - Immediately spawns isolated subagent terminals for every task requested by the Lead
/// - Forwards any inline subagent replies into live `tmux` terminals
pub fn send_lead_message(
    ctx: &LeadUseCaseContext<'_>,
    request: &LeadMessageRequest,
) -> Result<LeadTurnResponse, String> {
    let clean_msg = request.message.trim();
    if clean_msg.is_empty() {
        return Err("message cannot be empty".to_string());
    }
    let project = ctx
        .session
        .projects
        .find_by_id(&request.project_id)?
        .ok_or_else(|| format!("project '{}' does not exist", request.project_id))?;

    let memory_doc = read_project_memory(ctx.session.projects, ctx.session.memory, project.id())?;
    let has_agents = ctx.session.memory.has_agents_md(project.relative_path());
    let tasks = ctx.session.tasks.list_by_project(project.id())?;
    let sessions = ctx.session.sessions.list(Some(project.id()))?;
    let thread = read_lead_thread(ctx.lead_store, project.id())?;

    let now = ctx.clock.now_unix();
    let prompt = LeadPromptBuilder::build(
        &project,
        &memory_doc.content,
        has_agents,
        &tasks,
        &sessions,
        &thread,
        clean_msg,
        &request.attachment_paths,
    );

    // Saved before the provider runs: a failed turn must not lose what the operator wrote.
    update_lead_thread(ctx.lead_store, project.id(), |thread| {
        let position = thread.messages.len();
        thread.push_message(message(
            "usr",
            LeadMessageRole::User,
            now,
            position,
            None,
            clean_msg,
        ));
    })?;

    let result = run_lead_turn(ctx, request, &project, &tasks, &thread, &prompt, now);
    if let Err(err) = &result {
        update_lead_thread(ctx.lead_store, project.id(), |thread| {
            let position = thread.messages.len();
            thread.push_message(message(
                "sys-error",
                LeadMessageRole::System,
                now,
                position,
                None,
                &format!("Project Lead turn failed: {err}"),
            ));
        })?;
    }
    result
}

/// Provider call plus everything the Lead asked for in its reply.
fn run_lead_turn(
    ctx: &LeadUseCaseContext<'_>,
    request: &LeadMessageRequest,
    project: &Project,
    tasks: &[Task],
    thread: &LeadThread,
    prompt: &str,
    now: u64,
) -> Result<LeadTurnResponse, String> {
    ctx.session
        .memory
        .ensure_workspace(project.relative_path())?;
    let live_profiles = profiles_with_live_quotas(ctx.quotas, ctx.session.providers)?;
    let preferred = request
        .provider_override
        .as_deref()
        .or(thread.active_provider_id.as_deref());
    let (mut rec, mut failover_notice) =
        select_lead_provider(&live_profiles, ctx.triage_runner, preferred, None)?;

    let invoke = |recommendation: &ModelRecommendation| -> Result<String, String> {
        let rt = ctx
            .session
            .runtime_settings
            .iter()
            .find(|r| r.provider_id == recommendation.provider_id);
        ctx.triage_runner.run_scoping_prompt(
            project.relative_path(),
            recommendation,
            rt.and_then(|r| r.binary.as_deref()),
            rt.and_then(|r| r.config_dir.as_deref()),
            prompt,
        )
    };

    let raw_output = match invoke(&rec) {
        Ok(out) if !is_rate_limited_reply(&out) => {
            let _ = record_launch_quota(
                ctx.quotas,
                ctx.session.providers,
                &rec.provider_id,
                TaskComplexity::Light,
                false,
            );
            out
        }
        Ok(rate_out) => {
            let _ =
                set_provider_quota(ctx.quotas, ctx.session.providers, &rec.provider_id, 0, None);
            let refreshed = profiles_with_live_quotas(ctx.quotas, ctx.session.providers)?;
            if let Ok((backup, _)) =
                select_lead_provider(&refreshed, ctx.triage_runner, None, Some(&rec.provider_id))
            {
                let prev_name = rec.provider_name.clone();
                rec = backup;
                failover_notice = Some(format!(
                    "Auto-failover: {} hit rate limit; Lead continued on {} ({}).",
                    prev_name, rec.provider_name, rec.model
                ));
                let retried = invoke(&rec)?;
                let _ = record_launch_quota(
                    ctx.quotas,
                    ctx.session.providers,
                    &rec.provider_id,
                    TaskComplexity::Light,
                    false,
                );
                retried
            } else {
                rate_out
            }
        }
        Err(err) if detect_rate_limit(&err) => {
            let _ =
                set_provider_quota(ctx.quotas, ctx.session.providers, &rec.provider_id, 0, None);
            let refreshed = profiles_with_live_quotas(ctx.quotas, ctx.session.providers)?;
            let (backup, _) =
                select_lead_provider(&refreshed, ctx.triage_runner, None, Some(&rec.provider_id))
                    .map_err(|_| err.clone())?;
            let prev_name = rec.provider_name.clone();
            rec = backup;
            failover_notice = Some(format!(
                "Auto-failover: {} hit rate limit; Lead continued on {} ({}).",
                prev_name, rec.provider_name, rec.model
            ));
            let retried = invoke(&rec)?;
            let _ = record_launch_quota(
                ctx.quotas,
                ctx.session.providers,
                &rec.provider_id,
                TaskComplexity::Light,
                false,
            );
            retried
        }
        Err(err) => return Err(err),
    };

    let parsed = parse_lead_output(&raw_output);
    let mut spawned_task_ids = Vec::new();
    let mut spawned_sessions = Vec::new();
    let mut spawn_errors = Vec::new();

    // Direct launch: spawn every subagent terminal the Lead requested right away.
    let latest_profiles = profiles_with_live_quotas(ctx.quotas, ctx.session.providers)?;
    let live_session_ctx = SessionUseCaseContext {
        providers: &latest_profiles,
        ..ctx.session
    };

    for (idx, spec) in parsed.spawn_tasks.iter().enumerate() {
        let resolved_task_id = if let Some(existing_id) = spec
            .existing_task_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if tasks.iter().any(|t| t.id() == existing_id) {
                existing_id.to_string()
            } else {
                format!("{}-lead-{now}-{idx}", project.id())
            }
        } else {
            format!("{}-lead-{now}-{idx}", project.id())
        };

        if ctx.session.tasks.find_by_id(&resolved_task_id)?.is_none() {
            let input = NewTaskInput {
                id: resolved_task_id.clone(),
                project_id: project.id().to_string(),
                external_code: None,
                title: spec.title.trim().to_string(),
                description: spec.description.trim().to_string(),
                status: KanbanStatus::Todo,
                priority: spec.priority,
                complexity: spec.complexity,
                verification_command: None,
                depends_on: Vec::new(),
                blocked_by: None,
            };
            let created = if !request.attachment_paths.is_empty() && idx == 0 {
                create_task_with_attachments(
                    ctx.session.projects,
                    ctx.session.tasks,
                    ctx.attachments,
                    input,
                    &request.attachment_paths,
                )
            } else {
                create_task(ctx.session.projects, ctx.session.tasks, input)
            };
            if let Err(err) = created {
                spawn_errors.push(format!("{}: {err}", spec.title));
                continue;
            }
        }

        let launched = launch_isolated_task_session(
            &live_session_ctx,
            &LaunchTaskInput {
                task_id: resolved_task_id.clone(),
                mode: spec.mode,
                required_capabilities: Vec::new(),
                provider_override: None,
                initial_message: spec.initial_instruction.clone(),
                resume: false,
            },
        );
        match launched {
            Ok(session) => {
                let _ = record_launch_quota(
                    ctx.quotas,
                    ctx.session.providers,
                    &session.provider_id,
                    spec.complexity,
                    session.status == SessionStatus::RateLimited,
                );
                spawned_task_ids.push(resolved_task_id);
                spawned_sessions.push(session);
            }
            Err(err) => {
                spawned_task_ids.push(resolved_task_id);
                spawn_errors.push(format!("{}: {err}", spec.title));
            }
        }
    }

    // Forward any inline subagent replies straight into their live tmux terminals.
    let mut action_errors = Vec::new();
    if !parsed.reply_to_subagents.is_empty() {
        let current_sessions = ctx.session.sessions.list(Some(project.id()))?;
        for sub_reply in &parsed.reply_to_subagents {
            let live = current_sessions
                .iter()
                .filter(|s| s.task_id == sub_reply.task_id && s.status == SessionStatus::Running)
                .find_map(|s| s.tmux_session.as_deref());
            let sent = match live {
                Some(tmux) => ctx.manual.send_input(tmux, sub_reply.message.trim()),
                None => Err("it has no live terminal".to_string()),
            };
            if let Err(err) = sent {
                action_errors.push(format!("Could not reply to {}: {err}", sub_reply.task_id));
            }
        }
    }

    let mut worktree_releases = Vec::new();
    for done_id in &parsed.mark_done_task_ids {
        let in_project =
            tasks.iter().any(|t| t.id() == done_id) || spawned_task_ids.contains(done_id);
        let closed = if in_project {
            ctx.closer.close_task(done_id)
        } else {
            Err("it is not a task of this project".to_string())
        };
        match closed {
            Ok(released) => worktree_releases.extend(released),
            Err(err) => action_errors.push(format!("Could not close {done_id}: {err}")),
        }
    }

    let summary = parsed
        .summary_update
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let thread = update_lead_thread(ctx.lead_store, project.id(), |thread| {
        if let Some(notice) = &failover_notice {
            let position = thread.messages.len();
            thread.push_message(message(
                "sys-fo",
                LeadMessageRole::System,
                now,
                position,
                Some(&rec),
                notice,
            ));
        }
        thread.set_active_provider(Some(rec.provider_id.clone()));
        if let Some(summary) = summary {
            thread.set_summary(summary);
        }
        let position = thread.messages.len();
        thread.push_message(LeadMessage {
            spawned_task_ids: spawned_task_ids.clone(),
            ..message(
                "lead",
                LeadMessageRole::Lead,
                now,
                position,
                Some(&rec),
                &parsed.reply,
            )
        });
    })?;

    Ok(LeadTurnResponse {
        thread,
        provider_id: rec.provider_id,
        provider_name: rec.provider_name,
        model: rec.model,
        failover_notice,
        spawned_sessions,
        spawn_errors,
        action_errors,
        worktree_releases,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, VecDeque};
    use std::sync::Mutex;

    use super::*;
    use crate::application::ports::{
        AgentCommandSpec, AgentRunner, MemoryStore, ProjectRepository, RunnerResolver,
        SessionLogStore, SessionOutcome, SessionRepository, SessionRequest, TaskRepository,
    };
    use crate::domain::mcp::ZeroBloatMcpSelector;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::quota::QuotaState;
    use crate::domain::routing::ProviderKind;
    use crate::domain::session::SessionLogEntry;

    struct FakeProjects(Vec<Project>);
    impl ProjectRepository for FakeProjects {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(self.0.clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self.0.iter().find(|p| p.id() == id).cloned())
        }
        fn save(&self, _project: &Project) -> Result<(), String> {
            Ok(())
        }
    }

    #[derive(Default)]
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
            let mut g = self.0.lock().unwrap();
            g.retain(|t| t.id() != task.id());
            g.push(task.clone());
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeSessions(Mutex<Vec<SessionRecord>>);
    impl SessionRepository for FakeSessions {
        fn list(&self, project_id: Option<&str>) -> Result<Vec<SessionRecord>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|s| project_id.map(|p| s.project_id == p).unwrap_or(true))
                .cloned()
                .collect())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String> {
            Ok(self.0.lock().unwrap().iter().find(|s| s.id == id).cloned())
        }
        fn save(&self, record: &SessionRecord) -> Result<(), String> {
            let mut g = self.0.lock().unwrap();
            g.retain(|s| s.id != record.id);
            g.push(record.clone());
            Ok(())
        }
    }

    struct FakeMemory;
    impl MemoryStore for FakeMemory {
        fn read_memory(&self, _project_path: &str) -> Result<Option<String>, String> {
            Ok(Some("# MEMORY\n44 tests pass.".into()))
        }
        fn save_memory(&self, _project_path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
        fn save_kanban_md(&self, _project_path: &str, _content: &str) -> Result<String, String> {
            Ok("kanban.md".into())
        }
        fn has_agents_md(&self, _project_path: &str) -> bool {
            true
        }
    }

    #[derive(Default)]
    struct FakeLogs;
    impl SessionLogStore for FakeLogs {
        fn log_path_for(&self, session_id: &str) -> String {
            format!("{session_id}.jsonl")
        }
        fn append(&self, _session_id: &str, _entry: &SessionLogEntry) -> Result<(), String> {
            Ok(())
        }
        fn read_recent(
            &self,
            _session_id: &str,
            _max: usize,
        ) -> Result<Vec<SessionLogEntry>, String> {
            Ok(vec![])
        }
    }

    #[derive(Default)]
    struct FakeQuotas(Mutex<HashMap<String, QuotaState>>);
    impl QuotaRepository for FakeQuotas {
        fn list(&self) -> Result<Vec<QuotaState>, String> {
            Ok(self.0.lock().unwrap().values().cloned().collect())
        }
        fn find_by_provider(&self, provider_id: &str) -> Result<Option<QuotaState>, String> {
            Ok(self.0.lock().unwrap().get(provider_id).cloned())
        }
        fn save(&self, state: &QuotaState) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .insert(state.provider_id.clone(), state.clone());
            Ok(())
        }
    }

    struct FakeRunner;
    impl AgentRunner for FakeRunner {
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
            Ok(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some(format!("kleiber-{}", request.session_id)),
                output_summary: "Started subagent terminal.".into(),
                raw_lines: vec![],
            })
        }
    }

    struct FakeResolver(FakeRunner);
    impl RunnerResolver for FakeResolver {
        fn resolve(&self, _kind: &ProviderKind) -> Result<&dyn AgentRunner, String> {
            Ok(&self.0)
        }
    }

    struct FakeTriageRunner {
        replies: Mutex<VecDeque<Result<String, String>>>,
        called_providers: Mutex<Vec<String>>,
    }
    impl FakeTriageRunner {
        fn new(replies: Vec<Result<String, String>>) -> Self {
            Self {
                replies: Mutex::new(replies.into()),
                called_providers: Mutex::new(vec![]),
            }
        }
    }
    impl TriageRunner for FakeTriageRunner {
        fn supports(&self, kind: &ProviderKind) -> bool {
            matches!(
                kind,
                ProviderKind::ClaudeCli | ProviderKind::AgyCli | ProviderKind::CodexCli
            )
        }
        fn run_scoping_prompt(
            &self,
            _working_dir: &str,
            recommendation: &ModelRecommendation,
            _binary: Option<&str>,
            _config_dir: Option<&str>,
            _prompt: &str,
        ) -> Result<String, String> {
            self.called_providers
                .lock()
                .unwrap()
                .push(recommendation.provider_id.clone());
            self.replies.lock().unwrap().pop_front().unwrap()
        }
    }

    #[derive(Default)]
    struct FakeLeadStore(Mutex<HashMap<String, String>>);
    impl LeadThreadStore for FakeLeadStore {
        fn thread_path_for(&self, project_id: &str) -> String {
            format!("~/.kleiber/projects/{project_id}/lead-thread.md")
        }
        fn read_thread(&self, project_id: &str) -> Result<Option<String>, String> {
            Ok(self.0.lock().unwrap().get(project_id).cloned())
        }
        fn write_thread(&self, project_id: &str, markdown: &str) -> Result<String, String> {
            self.0
                .lock()
                .unwrap()
                .insert(project_id.to_string(), markdown.to_string());
            Ok(self.thread_path_for(project_id))
        }
        fn update_thread(
            &self,
            project_id: &str,
            update: &mut dyn FnMut(Option<String>) -> String,
        ) -> Result<(), String> {
            let mut threads = self.0.lock().unwrap();
            let next = update(threads.get(project_id).cloned());
            threads.insert(project_id.to_string(), next);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeManual {
        sent: Mutex<Vec<(String, String)>>,
    }
    impl ManualSessionController for FakeManual {
        fn capture_pane(&self, _tmux_session: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn send_input(&self, tmux_session: &str, input: &str) -> Result<(), String> {
            self.sent
                .lock()
                .unwrap()
                .push((tmux_session.to_string(), input.to_string()));
            Ok(())
        }
        fn close_session(&self, _tmux_session: &str) -> Result<(), String> {
            Ok(())
        }
    }

    struct FakeAttachments;
    impl AttachmentStore for FakeAttachments {
        fn source_size(&self, _source_path: &str) -> Result<u64, String> {
            Ok(128)
        }
        fn read_source(&self, _source_path: &str) -> Result<Vec<u8>, String> {
            Ok(vec![])
        }
        fn store(&self, _source_path: &str, _stored_path: &str) -> Result<(), String> {
            Ok(())
        }
        fn read_stored(&self, _stored_path: &str) -> Result<Vec<u8>, String> {
            Ok(vec![])
        }
        fn remove(&self, _stored_path: &str) -> Result<(), String> {
            Ok(())
        }
        fn remove_task(&self, _task_id: &str) -> Result<(), String> {
            Ok(())
        }
        fn absolute_path(&self, stored_path: &str) -> String {
            stored_path.to_string()
        }
    }

    struct FakeClock(Mutex<u64>);
    impl Clock for FakeClock {
        fn now_unix(&self) -> u64 {
            let mut g = self.0.lock().unwrap();
            *g += 1;
            *g
        }
    }

    #[derive(Default)]
    struct FakeCloser(Mutex<Vec<String>>);
    impl TaskCloser for FakeCloser {
        fn close_task(&self, task_id: &str) -> Result<Vec<WorktreeRelease>, String> {
            if task_id == "t-blocked" {
                return Err("unfinished dependencies".into());
            }
            self.0.lock().unwrap().push(task_id.to_string());
            Ok(vec![])
        }
    }

    struct FakeWorktrees;
    impl crate::application::ports::WorktreeManager for FakeWorktrees {
        fn ensure_worktree(
            &self,
            _: &str,
            plan: &crate::domain::worktree::WorktreePlan,
        ) -> Result<String, String> {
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

    /// Everything a Lead turn needs around one scripted provider.
    struct World {
        projects: FakeProjects,
        tasks: FakeTasks,
        sessions: FakeSessions,
        quotas: FakeQuotas,
        resolver: FakeResolver,
        providers: Vec<ProviderProfile>,
        lead_store: FakeLeadStore,
        manual: FakeManual,
        closer: FakeCloser,
        clock: FakeClock,
        worktrees: FakeWorktrees,
    }

    impl World {
        fn new() -> Self {
            Self {
                projects: FakeProjects(vec![Project::new(
                    "p1",
                    "PaceLoad",
                    "~/Projects/paceload",
                    ProjectKind::GitRepository,
                    ProjectPhase::Prioritized,
                )
                .unwrap()]),
                tasks: FakeTasks::default(),
                sessions: FakeSessions::default(),
                quotas: FakeQuotas::default(),
                resolver: FakeResolver(FakeRunner),
                providers: ProviderProfile::default_reference_profiles(),
                lead_store: FakeLeadStore::default(),
                manual: FakeManual::default(),
                closer: FakeCloser::default(),
                clock: FakeClock(Mutex::new(1000)),
                worktrees: FakeWorktrees,
            }
        }

        fn add_task(&self, id: &str, project_id: &str) {
            let task = Task::new(NewTaskInput {
                id: id.into(),
                project_id: project_id.into(),
                external_code: None,
                title: format!("Task {id}"),
                description: String::new(),
                status: KanbanStatus::Todo,
                priority: crate::domain::task::TaskPriority::Medium,
                complexity: TaskComplexity::Standard,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            })
            .unwrap();
            self.tasks.save(&task).unwrap();
        }

        fn send(&self, runner: &dyn TriageRunner, text: &str) -> Result<LeadTurnResponse, String> {
            let ctx = LeadUseCaseContext {
                session: SessionUseCaseContext {
                    projects: &self.projects,
                    tasks: &self.tasks,
                    memory: &FakeMemory,
                    sessions: &self.sessions,
                    logs: &FakeLogs,
                    runners: &self.resolver,
                    providers: &self.providers,
                    runtime_settings: &[],
                    mcp_catalog: &[],
                    rtk_enabled: false,
                    worktrees: Some(&self.worktrees),
                    attachments: None,
                    permission_mode: Default::default(),
                },
                quotas: &self.quotas,
                triage_runner: runner,
                lead_store: &self.lead_store,
                manual: &self.manual,
                attachments: &FakeAttachments,
                clock: &self.clock,
                closer: &self.closer,
            };
            send_lead_message(
                &ctx,
                &LeadMessageRequest {
                    project_id: "p1".into(),
                    message: text.into(),
                    provider_override: None,
                    attachment_paths: vec![],
                },
            )
        }

        fn stored(&self) -> Vec<(LeadMessageRole, String)> {
            read_lead_thread(&self.lead_store, "p1")
                .unwrap()
                .messages
                .into_iter()
                .map(|m| (m.role, m.text))
                .collect()
        }
    }

    #[test]
    fn a_failed_turn_keeps_the_operator_message_and_records_why() {
        let world = World::new();
        let runner = FakeTriageRunner::new(vec![Err("claude: not found".into())]);
        assert!(world.send(&runner, "Long request").is_err());
        assert_eq!(
            world.stored(),
            vec![
                (LeadMessageRole::User, "Long request".to_string()),
                (
                    LeadMessageRole::System,
                    "Project Lead turn failed: claude: not found".to_string()
                ),
            ]
        );
    }

    #[test]
    fn events_reported_while_the_lead_thinks_stay_in_the_thread() {
        struct Reporting<'a>(&'a FakeLeadStore);
        impl TriageRunner for Reporting<'_> {
            fn supports(&self, _: &ProviderKind) -> bool {
                true
            }
            fn run_scoping_prompt(
                &self,
                _: &str,
                _: &ModelRecommendation,
                _: Option<&str>,
                _: Option<&str>,
                _: &str,
            ) -> Result<String, String> {
                append_subagent_event(self.0, "p1", "t9", None, None, None, "Gate passed", 5)?;
                Ok(r#"{"reply":"ok"}"#.into())
            }
        }
        let world = World::new();
        let response = world
            .send(&Reporting(&world.lead_store), "status?")
            .unwrap();
        let texts: Vec<&str> = response
            .thread
            .messages
            .iter()
            .map(|m| m.text.as_str())
            .collect();
        assert_eq!(texts, ["status?", "Gate passed", "ok"]);
        assert_eq!(world.stored().len(), 3);
    }

    #[test]
    fn a_structured_reply_that_mentions_limits_is_not_a_rate_limit() {
        let world = World::new();
        let runner = FakeTriageRunner::new(vec![Ok(
            r#"{"reply":"I will fix the usage limit label","spawn_tasks":[{"title":"Fix it"}]}"#
                .into(),
        )]);
        let response = world.send(&runner, "fix the label").unwrap();
        assert_eq!(response.failover_notice, None);
        assert_eq!(response.spawned_sessions.len(), 1);
        assert_eq!(runner.called_providers.lock().unwrap().len(), 1);

        let limited = FakeTriageRunner::new(vec![
            Ok("You've hit your usage limit".into()),
            Ok(r#"{"reply":"second provider"}"#.into()),
        ]);
        let response = world.send(&limited, "again").unwrap();
        assert!(response.failover_notice.is_some());
    }

    #[test]
    fn closes_tasks_through_the_full_cleanup_and_reports_what_it_could_not_do() {
        let world = World::new();
        world.add_task("t-ok", "p1");
        world.add_task("t-blocked", "p1");
        world.add_task("t-other", "p2");
        let runner = FakeTriageRunner::new(vec![Ok(r#"{"reply":"closing",
            "reply_to_subagents":[{"task_id":"t-ok","message":"stop"}],
            "mark_done_task_ids":["t-ok","t-blocked","t-other"]}"#
            .into())]);
        let response = world.send(&runner, "close them").unwrap();
        assert_eq!(*world.closer.0.lock().unwrap(), ["t-ok"]);
        assert_eq!(
            response.action_errors,
            [
                "Could not reply to t-ok: it has no live terminal",
                "Could not close t-blocked: unfinished dependencies",
                "Could not close t-other: it is not a task of this project",
            ]
        );
    }

    #[test]
    fn the_first_subagent_already_runs_in_its_own_worktree() {
        let world = World::new();
        world.add_task("t1", "p1");
        world.add_task("t2", "p1");
        let start = |id: &str| {
            Ok(format!(
                r#"{{"reply":"On it.","spawn_tasks":[{{"title":"Go","existing_task_id":"{id}"}}]}}"#
            ))
        };
        let runner = FakeTriageRunner::new(vec![start("t1"), start("t2")]);
        let response = world.send(&runner, "Start t1").unwrap();
        assert_eq!(response.spawn_errors, Vec::<String>::new());
        assert_eq!(
            response.spawned_sessions[0].worktree_path.as_deref(),
            Some("/wt/p1/t1")
        );

        // Work already begun in the main working tree is continued there, not hidden.
        let mut finished = response.spawned_sessions[0].clone();
        finished.status = SessionStatus::Completed;
        world.sessions.save(&finished).unwrap();
        let mut in_main_tree = finished;
        in_main_tree.id = "s-t2".into();
        in_main_tree.task_id = "t2".into();
        in_main_tree.worktree_path = None;
        world.sessions.save(&in_main_tree).unwrap();
        let response = world.send(&runner, "Start t2").unwrap();
        assert_eq!(response.spawn_errors, Vec::<String>::new());
        assert_eq!(response.spawned_sessions[0].worktree_path, None);
    }

    #[test]
    fn lead_launches_subagents_directly_handles_rate_limit_failover_and_records_subagent_events() {
        let projects = FakeProjects(vec![Project::new(
            "p1",
            "PaceLoad",
            "~/Projects/paceload",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap()]);
        let tasks = FakeTasks::default();
        let sessions = FakeSessions::default();
        let logs = FakeLogs;
        let quotas = FakeQuotas::default();
        let resolver = FakeResolver(FakeRunner);
        let providers = ProviderProfile::default_reference_profiles();
        let mcps = ZeroBloatMcpSelector::default_catalog();
        let lead_store = FakeLeadStore::default();
        let manual = FakeManual::default();
        let attachments = FakeAttachments;
        let clock = FakeClock(Mutex::new(1000));

        // 1st call rate-limits on first provider -> auto-failover to backup -> spawns subagent directly!
        let triage = FakeTriageRunner::new(vec![
            Err("You've hit your usage limit".into()),
            Ok(r#"{"reply":"Spawned Strava proxy subagent.","summary_update":"Working on Strava proxy.","spawn_tasks":[{"title":"Strava OAuth proxy","description":"Implement OAuth handler","priority":"high","complexity":"standard","mode":"conductor"}]}"#.into()),
        ]);

        let ctx = LeadUseCaseContext {
            session: SessionUseCaseContext {
                projects: &projects,
                tasks: &tasks,
                memory: &FakeMemory,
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
            },
            quotas: &quotas,
            triage_runner: &triage,
            lead_store: &lead_store,
            manual: &manual,
            attachments: &attachments,
            clock: &clock,
            closer: &FakeCloser::default(),
        };

        let response = send_lead_message(
            &ctx,
            &LeadMessageRequest {
                project_id: "p1".into(),
                message: "Build the Strava OAuth proxy now".into(),
                provider_override: None,
                attachment_paths: vec![],
            },
        )
        .unwrap();

        assert!(response.failover_notice.is_some());
        assert_eq!(triage.called_providers.lock().unwrap().len(), 2);
        assert_eq!(response.spawned_sessions.len(), 1);
        assert!(response.spawn_errors.is_empty());
        assert_eq!(response.thread.summary, "Working on Strava proxy.");
        assert_eq!(response.thread.messages.len(), 3); // user + system failover + lead

        let spawned_task_id = response.spawned_sessions[0].task_id.clone();

        // Subagent reports completion back into the main Lead thread.
        let updated = append_subagent_event(
            &lead_store,
            "p1",
            &spawned_task_id,
            Some(&response.spawned_sessions[0].id),
            Some("Claude Code"),
            Some("sonnet"),
            "Verification gate passed; task closed.",
            2000,
        )
        .unwrap();
        assert_eq!(updated.messages.len(), 4);
        assert_eq!(
            updated.messages.last().unwrap().role,
            LeadMessageRole::SubagentEvent
        );

        // Restore first provider quota and test explicit manual Lead failover.
        set_provider_quota(&quotas, &providers, "claude-personal", 100, None).unwrap();
        let switched = failover_lead(&ctx, "p1", None).unwrap();
        assert_ne!(switched.provider_id, response.provider_id);
        assert_eq!(
            switched.thread.active_provider_id.as_deref(),
            Some(switched.provider_id.as_str())
        );

        // Editing lead-thread.md directly persists cleanly.
        let edited = save_lead_thread_markdown(
            &lead_store,
            "p1",
            "# Project Lead Thread\n\n## Summary\nEdited\n\n## Thread\n",
        )
        .unwrap();
        assert_eq!(edited.summary, "Edited");
    }
}
