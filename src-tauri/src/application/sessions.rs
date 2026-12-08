use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::application::kanban::read_project_memory;
use crate::application::ports::{
    MemoryStore, ProjectRepository, RunnerResolver, SessionLivenessProbe, SessionLogStore,
    SessionRepository, SessionRequest, TaskRepository,
};
use crate::domain::context_pack::{ContextPack, ContextPackBuilder, ContextPackInput};
use crate::domain::mcp::{McpSelection, McpServerSpec, ZeroBloatMcpSelector};
use crate::domain::routing::{ModelRecommendation, ProviderProfile, RoutingPolicy};
use crate::domain::session::{
    detect_rate_limit, ExecutionMode, SessionLogEntry, SessionRecord, SessionStatus,
};
use crate::domain::task::KanbanStatus;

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
}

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
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn select_providers_pool(
    providers: &[ProviderProfile],
    provider_override: Option<&str>,
) -> Result<Vec<ProviderProfile>, String> {
    if let Some(id) = provider_override.filter(|s| !s.trim().is_empty()) {
        let found = providers
            .iter()
            .find(|p| p.id == id && p.enabled)
            .cloned()
            .ok_or_else(|| format!("provider '{id}' is not configured or enabled"))?;
        return Ok(vec![found]);
    }
    Ok(providers.to_vec())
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

    let pool = select_providers_pool(ctx.providers, input.provider_override.as_deref())?;
    let recommendation =
        RoutingPolicy::recommend(task.complexity(), &pool).map_err(|e| e.to_string())?;

    let mcp_selection = ZeroBloatMcpSelector::select(&input.required_capabilities, ctx.mcp_catalog);
    let memory_doc = read_project_memory(ctx.projects, ctx.memory, project.id())?;
    let has_agents_md = ctx.memory.has_agents_md(project.relative_path());

    let mut context_pack = ContextPackBuilder::build(ContextPackInput {
        project: &project,
        task: &task,
        memory: &memory_doc,
        has_agents_md,
        allowed_mcps: &mcp_selection.selected_servers,
        rtk_enabled: ctx.rtk_enabled,
    });
    if let Some(note) = input
        .initial_message
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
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
        rtk_enabled: ctx.rtk_enabled,
        provider_binary,
        provider_config_dir,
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
    })
}

/// Launches a fresh-context session for a task, guarding against concurrent repo collisions,
/// moving the task to `InProgress`, persisting metadata to SQLite, and streaming logs to `.jsonl`.
pub fn launch_task_session(
    ctx: &SessionUseCaseContext<'_>,
    input: &LaunchTaskInput,
) -> Result<SessionRecord, String> {
    let plan = prepare_task_launch(ctx, input)?;

    // Collision guard: never start two concurrent sessions in the same project directory.
    let existing = ctx.sessions.list(Some(&plan.project_id))?;
    if let Some(active) = existing.iter().find(|s| s.status == SessionStatus::Running) {
        return Err(format!(
            "project '{}' already has an active running session ('{}')",
            plan.project_name, active.id
        ));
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
    let session_id = format!("sess-{}-{}", plan.task_id, started_at);
    let log_path = ctx.logs.log_path_for(&session_id);

    ctx.logs.append(
        &session_id,
        &SessionLogEntry {
            timestamp_unix: started_at,
            stream: "system".to_string(),
            message: format!(
                "Launching {} ({}) in {:?} mode | MCPs: {:?} (saved ~{} tokens) | rtk: {}",
                plan.recommendation.provider_name,
                plan.recommendation.model,
                plan.mode,
                plan.mcp_selection.selected_servers,
                plan.mcp_selection.estimated_tokens_saved,
                plan.rtk_enabled
            ),
        },
    )?;

    let runner = ctx.runners.resolve(&plan.recommendation.provider_kind)?;
    let (provider_binary, provider_config_dir) =
        runtime_for(ctx.runtime_settings, &plan.recommendation.provider_id);
    let request = SessionRequest {
        session_id: session_id.clone(),
        working_dir: plan.working_dir.clone(),
        mode: plan.mode,
        recommendation: plan.recommendation.clone(),
        context_pack_md: plan.context_pack.prompt_markdown.clone(),
        allowed_mcps: plan.mcp_selection.selected_servers.clone(),
        rtk_enabled: plan.rtk_enabled,
        provider_binary,
        provider_config_dir,
    };

    let outcome = runner.launch_session(&request)?;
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

    let record = SessionRecord {
        id: session_id,
        project_id: plan.project_id,
        task_id: plan.task_id,
        provider_id: plan.recommendation.provider_id,
        provider_name: plan.recommendation.provider_name,
        provider_kind: plan.recommendation.provider_kind,
        model: plan.recommendation.model,
        effort: plan.recommendation.effort,
        mode: plan.mode,
        status: final_status,
        allowed_mcps: plan.mcp_selection.selected_servers,
        estimated_mcp_tokens_saved: plan.mcp_selection.estimated_tokens_saved,
        rtk_enabled: plan.rtk_enabled,
        log_path,
        tmux_session: outcome.tmux_session,
        command_preview: plan.command_preview,
        started_at_unix: started_at,
        finished_at_unix: finished_at,
        exit_code: outcome.exit_code,
        output_summary: outcome.output_summary,
    };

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
                }
            }
        }
    }
    sessions.sort_by_key(|a| std::cmp::Reverse(a.started_at_unix));
    Ok(sessions)
}

pub fn read_session_logs(
    store: &dyn SessionLogStore,
    session_id: &str,
    max_entries: usize,
) -> Result<Vec<SessionLogEntry>, String> {
    store.read_recent(session_id, max_entries)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::application::ports::{AgentCommandSpec, AgentRunner, SessionOutcome};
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
        };

        let input = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Conductor,
            required_capabilities: vec![],
            provider_override: Some("claude-personal".into()),
            initial_message: Some("Secrets are uploaded, continue.".into()),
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
        };

        let bad_override = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Orchestrator,
            required_capabilities: vec![],
            provider_override: Some("unknown-provider".into()),
            initial_message: None,
        };
        assert!(prepare_task_launch(&ctx, &bad_override).is_err());

        let valid = LaunchTaskInput {
            task_id: "t1".into(),
            mode: ExecutionMode::Orchestrator,
            required_capabilities: vec!["design".into()],
            provider_override: None,
            initial_message: None,
        };
        let record = launch_task_session(&ctx, &valid).unwrap();
        assert_eq!(record.status, SessionStatus::RateLimited);
        assert_eq!(record.allowed_mcps, vec!["design-canvas"]);
        assert!(record.finished_at_unix.is_some());
    }
}
