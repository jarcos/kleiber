//! Resume and failover behaviour across providers, exercised through fake ports.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::application::ports::*;
use crate::application::quota::{failover_session, set_provider_quota, HandoffSources};
use crate::application::sessions::{launch_task_session, LaunchTaskInput, SessionUseCaseContext};
use crate::domain::mcp::ZeroBloatMcpSelector;
use crate::domain::permission::TerminalPermissionMode;
use crate::domain::project::{Project, ProjectKind, ProjectPhase};
use crate::domain::quota::QuotaState;
use crate::domain::routing::{ModelEffort, ProviderKind, ProviderProfile, TaskComplexity};
use crate::domain::session::{ExecutionMode, SessionLogEntry, SessionRecord, SessionStatus};
use crate::domain::task::{KanbanStatus, NewTaskInput, Task, TaskPriority};
use crate::domain::worktree::{WorktreePlan, WorktreeStatus};
use crate::infrastructure::agents::executor::{ProcessExecutor, ProcessOutput};
use crate::infrastructure::agents::registry::AgentRunnerRegistry;

const PREVIOUS: &str = "antigravity";
const BACKUP: &str = "claude-personal";

#[derive(Default)]
struct World {
    quotas: Mutex<HashMap<String, QuotaState>>,
    tasks: Mutex<Vec<Task>>,
    sessions: Mutex<Vec<SessionRecord>>,
    logs: Mutex<Vec<(String, SessionLogEntry)>>,
    handoffs: Mutex<Vec<String>>,
    requests: Mutex<Vec<SessionRequest>>,
    pane: Option<String>,
    launch_fails: bool,
}

impl QuotaRepository for World {
    fn list(&self) -> Result<Vec<QuotaState>, String> {
        Ok(self.quotas.lock().unwrap().values().cloned().collect())
    }
    fn find_by_provider(&self, id: &str) -> Result<Option<QuotaState>, String> {
        Ok(self.quotas.lock().unwrap().get(id).cloned())
    }
    fn save(&self, state: &QuotaState) -> Result<(), String> {
        let mut quotas = self.quotas.lock().unwrap();
        quotas.insert(state.provider_id.clone(), state.clone());
        Ok(())
    }
}

impl ProjectRepository for World {
    fn list(&self) -> Result<Vec<Project>, String> {
        Ok(vec![Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap()])
    }
    fn find_by_id(&self, _: &str) -> Result<Option<Project>, String> {
        Ok(ProjectRepository::list(self)?.pop())
    }
    fn save(&self, _: &Project) -> Result<(), String> {
        Ok(())
    }
}

impl TaskRepository for World {
    fn list_all(&self) -> Result<Vec<Task>, String> {
        Ok(self.tasks.lock().unwrap().clone())
    }
    fn list_by_project(&self, _: &str) -> Result<Vec<Task>, String> {
        self.list_all()
    }
    fn find_by_id(&self, id: &str) -> Result<Option<Task>, String> {
        Ok(self.list_all()?.into_iter().find(|t| t.id() == id))
    }
    fn save(&self, task: &Task) -> Result<(), String> {
        let mut tasks = self.tasks.lock().unwrap();
        tasks.retain(|t| t.id() != task.id());
        tasks.push(task.clone());
        Ok(())
    }
}

impl SessionRepository for World {
    fn list(&self, _: Option<&str>) -> Result<Vec<SessionRecord>, String> {
        Ok(self.sessions.lock().unwrap().clone())
    }
    fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String> {
        Ok(SessionRepository::list(self, None)?
            .into_iter()
            .find(|s| s.id == id))
    }
    fn save(&self, record: &SessionRecord) -> Result<(), String> {
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|s| s.id != record.id);
        sessions.push(record.clone());
        Ok(())
    }
}

impl SessionLogStore for World {
    fn log_path_for(&self, id: &str) -> String {
        format!("{id}.jsonl")
    }
    fn append(&self, id: &str, entry: &SessionLogEntry) -> Result<(), String> {
        self.logs
            .lock()
            .unwrap()
            .push((id.to_string(), entry.clone()));
        Ok(())
    }
    fn read_recent(&self, id: &str, _: usize) -> Result<Vec<SessionLogEntry>, String> {
        Ok(self
            .logs
            .lock()
            .unwrap()
            .iter()
            .filter(|(sid, _)| sid == id)
            .map(|(_, e)| e.clone())
            .collect())
    }
}

impl MemoryStore for World {
    fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
        Ok(Some("# MEMORY.md".into()))
    }
    fn save_memory(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
        Ok("kanban.md".into())
    }
    fn save_handoff_md(&self, _: &str, name: &str, content: &str) -> Result<String, String> {
        self.handoffs.lock().unwrap().push(content.to_string());
        Ok(format!("handoffs/{name}"))
    }
}

impl AgentRunner for World {
    fn provider_kind(&self) -> ProviderKind {
        ProviderKind::ClaudeCli
    }
    fn build_command(&self, request: &SessionRequest) -> Result<AgentCommandSpec, String> {
        Ok(AgentCommandSpec {
            program: "cli".into(),
            args: vec![],
            env: vec![],
            working_dir: request.working_dir.clone(),
            command_preview: "cli".into(),
        })
    }
    fn launch_session(&self, request: &SessionRequest) -> Result<SessionOutcome, String> {
        self.requests.lock().unwrap().push(request.clone());
        let status = if self.launch_fails {
            SessionStatus::Failed
        } else {
            SessionStatus::Running
        };
        Ok(SessionOutcome {
            status,
            exit_code: None,
            tmux_session: (!self.launch_fails).then(|| "kleiber-new".to_string()),
            output_summary: "command too long".into(),
            raw_lines: vec!["Started tmux session kleiber-new".into()],
        })
    }
}

impl RunnerResolver for World {
    fn resolve(&self, _: &ProviderKind) -> Result<&dyn AgentRunner, String> {
        Ok(self)
    }
}

impl SessionLivenessProbe for World {
    fn is_tmux_session_alive(&self, _: &str) -> bool {
        self.pane.is_some()
    }
    fn capture_tmux_pane(&self, _: &str) -> Result<String, String> {
        Ok(self.pane.clone().unwrap_or_default())
    }
}

impl RepositoryStateReader for World {
    fn working_state(&self, directory: &str) -> Result<String, String> {
        Ok(format!("state of {directory}"))
    }
}

impl WorktreeManager for World {
    fn ensure_worktree(&self, _: &str, plan: &WorktreePlan) -> Result<String, String> {
        Ok(format!("/worktrees/{}", plan.task_id))
    }
    fn status(&self, _: &str, _: &str, _: &str) -> Result<WorktreeStatus, String> {
        Err("unused".into())
    }
    fn fast_forward(&self, _: &str, _: &str) -> Result<bool, String> {
        Ok(false)
    }
    fn remove(&self, _: &str, _: &str, _: Option<&str>) -> Result<(), String> {
        Ok(())
    }
}

fn previous_session() -> SessionRecord {
    SessionRecord {
        id: "s-old".into(),
        project_id: "p1".into(),
        task_id: "t1".into(),
        provider_id: PREVIOUS.into(),
        provider_name: "Antigravity (Google AI Pro)".into(),
        provider_kind: ProviderKind::AgyCli,
        model: "gemini".into(),
        effort: ModelEffort::Medium,
        mode: ExecutionMode::Conductor,
        status: SessionStatus::Running,
        allowed_mcps: vec![],
        estimated_mcp_tokens_saved: 0,
        rtk_enabled: true,
        log_path: "s-old.jsonl".into(),
        tmux_session: Some("kleiber-old".into()),
        command_preview: "agy".into(),
        started_at_unix: 100,
        finished_at_unix: None,
        exit_code: None,
        output_summary: "Conductor session active in tmux 'kleiber-old'.".into(),
        worktree_path: None,
    }
}

fn world(session: SessionRecord) -> World {
    let task = Task::new(NewTaskInput {
        id: "t1".into(),
        project_id: "p1".into(),
        external_code: None,
        title: "Build failover".into(),
        description: String::new(),
        status: KanbanStatus::Todo,
        priority: TaskPriority::High,
        complexity: TaskComplexity::Standard,
        verification_command: None,
        depends_on: vec![],
        blocked_by: None,
    })
    .unwrap();
    World {
        tasks: Mutex::new(vec![task]),
        sessions: Mutex::new(vec![session]),
        ..World::default()
    }
}

fn with_context<T>(world: &World, run: impl FnOnce(&SessionUseCaseContext<'_>) -> T) -> T {
    let providers = ProviderProfile::default_reference_profiles();
    let live = crate::application::quota::profiles_with_live_quotas(world, &providers).unwrap();
    with_provider_context(world, &live, world, run)
}

fn with_provider_context<T>(
    world: &World,
    providers: &[ProviderProfile],
    runners: &dyn RunnerResolver,
    run: impl FnOnce(&SessionUseCaseContext<'_>) -> T,
) -> T {
    let catalog = ZeroBloatMcpSelector::default_catalog();
    run(&SessionUseCaseContext {
        projects: world,
        tasks: world,
        memory: world,
        sessions: world,
        logs: world,
        runners,
        providers,
        runtime_settings: &[],
        mcp_catalog: &catalog,
        rtk_enabled: true,
        worktrees: Some(world),
        attachments: None,
        permission_mode: TerminalPermissionMode::Skip,
    })
}

fn reference_failover_with_acp(
    world: &World,
) -> Result<crate::application::quota::FailoverResult, String> {
    struct SuccessfulExecutor;
    impl ProcessExecutor for SuccessfulExecutor {
        fn execute(&self, _: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            Ok(ProcessOutput {
                exit_code: 0,
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }

    let mut profiles = ProviderProfile::default_reference_profiles();
    profiles.push(ProviderProfile {
        id: "acp".into(),
        display_name: "ACP".into(),
        kind: ProviderKind::Acp,
        ..profiles[1].clone()
    });
    let registry = AgentRunnerRegistry::with_executor(
        std::env::temp_dir().join("kleiber-failover-acp-test"),
        Arc::new(SuccessfulExecutor),
    );
    let sources = HandoffSources {
        liveness: world,
        repository: world,
    };
    with_provider_context(world, &profiles, &registry, |ctx| {
        failover_session(ctx, world, &sources, "s-old")
    })
}

#[test]
fn failover_prefers_launchable_claude_at_40_percent_over_acp_at_100_percent() {
    let world = world(previous_session());
    let profiles = ProviderProfile::default_reference_profiles();
    set_provider_quota(&world, &profiles, PREVIOUS, 55, Some(80)).unwrap();
    set_provider_quota(&world, &profiles, BACKUP, 40, Some(80)).unwrap();

    let result = reference_failover_with_acp(&world).unwrap();

    assert_eq!(result.new_session.provider_id, BACKUP);
    assert_eq!(result.new_session.status, SessionStatus::Running);
    assert_eq!(world.handoffs.lock().unwrap().len(), 1);
    assert!(world.handoffs.lock().unwrap()[0].contains("Claude Code"));
    let source_quota = world.find_by_provider(PREVIOUS).unwrap().unwrap();
    assert_eq!(source_quota.window_5h_pct, 0);
    assert_eq!(source_quota.weekly_pct, 80);
    assert_eq!(
        SessionRepository::find_by_id(&world, "s-old")
            .unwrap()
            .unwrap()
            .status,
        SessionStatus::RateLimited
    );
}

#[test]
fn failover_with_only_unsupported_backup_preserves_all_stored_state() {
    let profiles = ProviderProfile::default_reference_profiles();
    for expired in [false, true] {
        let world = world(previous_session());
        let mut source = set_provider_quota(&world, &profiles, PREVIOUS, 55, Some(80)).unwrap();
        if expired {
            source.window_5h_reset_unix = 1;
            QuotaRepository::save(&world, &source).unwrap();
        }
        exhaust(&world, BACKUP);
        let quotas_before = world.quotas.lock().unwrap().clone();

        let error = reference_failover_with_acp(&world).unwrap_err();

        assert!(
            error.contains("no other provider has quota left"),
            "{error}"
        );
        assert_eq!(*world.quotas.lock().unwrap(), quotas_before);
        assert_eq!(*world.sessions.lock().unwrap(), [previous_session()]);
        assert!(world.handoffs.lock().unwrap().is_empty());
        assert!(world.logs.lock().unwrap().is_empty());
        assert_eq!(world.tasks.lock().unwrap()[0].status(), KanbanStatus::Todo);
    }
}

#[test]
fn failover_can_use_a_supported_backup_whose_quota_window_has_reset() {
    let world = world(previous_session());
    let profiles = ProviderProfile::default_reference_profiles();
    let mut backup = set_provider_quota(&world, &profiles, BACKUP, 0, Some(40)).unwrap();
    backup.window_5h_reset_unix = 1;
    QuotaRepository::save(&world, &backup).unwrap();

    let result = reference_failover_with_acp(&world).unwrap();

    assert_eq!(result.new_session.provider_id, BACKUP);
    let backup = world.find_by_provider(BACKUP).unwrap().unwrap();
    assert_eq!(backup.window_5h_pct, 90);
    assert_eq!(backup.weekly_pct, 37);
}

fn exhaust(world: &World, provider: &str) {
    let providers = ProviderProfile::default_reference_profiles();
    set_provider_quota(world, &providers, provider, 0, None).unwrap();
}

fn failover(world: &World) -> Result<crate::application::quota::FailoverResult, String> {
    let sources = HandoffSources {
        liveness: world,
        repository: world,
    };
    with_context(world, |ctx| failover_session(ctx, world, &sources, "s-old"))
}

fn resume(world: &World, picked: Option<&str>) -> Result<SessionRecord, String> {
    with_context(world, |ctx| {
        launch_task_session(
            ctx,
            &LaunchTaskInput {
                task_id: "t1".into(),
                mode: ExecutionMode::Conductor,
                required_capabilities: vec![],
                provider_override: picked.map(str::to_string),
                initial_message: Some("Keep the public API".into()),
                resume: true,
            },
        )
    })
}

fn ended(mut session: SessionRecord) -> SessionRecord {
    session.status = SessionStatus::Completed;
    session
}

fn last_request(world: &World) -> SessionRequest {
    world.requests.lock().unwrap().last().unwrap().clone()
}

#[test]
fn resume_reopens_the_previous_conversation_even_without_quota() {
    let world = world(ended(previous_session()));
    exhaust(&world, PREVIOUS);

    let record = resume(&world, None).unwrap();

    assert_eq!(record.provider_id, PREVIOUS);
    assert!(last_request(&world).resume);
}

#[test]
fn resume_on_a_provider_the_operator_picked_starts_fresh_and_respects_its_quota() {
    let other = world(ended(previous_session()));
    let record = resume(&other, Some(BACKUP)).unwrap();
    assert_eq!(record.provider_id, BACKUP);
    assert!(!last_request(&other).resume);

    let empty = world(ended(previous_session()));
    exhaust(&empty, BACKUP);
    assert!(resume(&empty, Some(BACKUP)).is_err());
}

#[test]
fn resume_returns_to_the_worktree_of_the_previous_session() {
    let mut session = ended(previous_session());
    session.worktree_path = Some("/worktrees/t1".into());
    let world = world(session);

    let record = resume(&world, None).unwrap();

    assert_eq!(record.worktree_path.as_deref(), Some("/worktrees/t1"));
    assert_eq!(last_request(&world).working_dir, "/worktrees/t1");
}

#[test]
fn failover_hands_the_real_session_context_to_the_new_agent() {
    let mut session = previous_session();
    session.worktree_path = Some("/worktrees/t1".into());
    let mut world = world(session);
    world.pane = Some("Implemented half of the parser".into());
    world
        .append(
            "s-old",
            &SessionLogEntry {
                timestamp_unix: 1,
                stream: "operator".into(),
                message: "Keep the public API".into(),
            },
        )
        .unwrap();

    let result = failover(&world).unwrap();

    assert_eq!(result.new_session.provider_id, BACKUP);
    let request = last_request(&world);
    assert!(!request.resume);
    assert_eq!(request.working_dir, "/worktrees/t1");
    for expected in [
        "Implemented half of the parser",
        "state of /worktrees/t1",
        "Keep the public API",
        result.handoff_path.as_str(),
    ] {
        assert!(request.context_pack_md.contains(expected), "{expected}");
    }
    let logs = world.read_recent(&result.new_session.id, 10).unwrap();
    assert!(logs.iter().any(|e| e.message.contains("Antigravity")
        && e.message.contains("Claude Code")
        && e.message.contains(&result.handoff_path)));
}

#[test]
fn failover_reads_the_captured_log_when_the_pane_is_gone() {
    let world = world(previous_session());
    for (stream, message) in [
        ("system", "Launching"),
        ("agent", "\u{1b}[32mRefactored the router\u{1b}[0m"),
    ] {
        world
            .append(
                "s-old",
                &SessionLogEntry {
                    timestamp_unix: 1,
                    stream: stream.into(),
                    message: message.into(),
                },
            )
            .unwrap();
    }

    failover(&world).unwrap();

    let handoff = world.handoffs.lock().unwrap()[0].clone();
    assert!(handoff.contains("Refactored the router"));
    assert!(!handoff.contains("Launching"));
}

#[test]
fn failover_works_without_any_captured_context_and_says_so() {
    let world = world(previous_session());
    world
        .append(
            "s-old",
            &SessionLogEntry {
                timestamp_unix: 1,
                stream: "agent".into(),
                message: "Started tmux session kleiber-old".into(),
            },
        )
        .unwrap();

    failover(&world).unwrap();

    assert!(world.handoffs.lock().unwrap()[0].contains("Previous session output is not available"));
}

#[test]
fn failover_without_any_alternative_reports_the_next_reset_and_changes_nothing() {
    let world = world(previous_session());
    exhaust(&world, BACKUP);
    let quotas_before = world.quotas.lock().unwrap().get(PREVIOUS).cloned();

    let error = failover(&world).unwrap_err();

    assert!(
        error.contains("no other provider has quota left"),
        "{error}"
    );
    assert!(error.contains("resets in 5h 0m"), "{error}");
    assert_eq!(world.sessions.lock().unwrap().clone(), [previous_session()]);
    assert_eq!(world.tasks.lock().unwrap()[0].status(), KanbanStatus::Todo);
    assert_eq!(
        world.quotas.lock().unwrap().get(PREVIOUS).cloned(),
        quotas_before
    );
    assert!(world.handoffs.lock().unwrap().is_empty());
}

#[test]
fn failover_keeps_the_previous_session_when_the_new_agent_cannot_start() {
    let mut world = world(previous_session());
    world.launch_fails = true;

    let error = failover(&world).unwrap_err();

    assert!(error.contains("command too long"), "{error}");
    let old = SessionRepository::find_by_id(&world, "s-old").unwrap();
    assert_eq!(old.unwrap().status, SessionStatus::Running);
}

#[test]
fn every_interactive_launch_path_carries_the_default_permission_mode() {
    // `with_context` runs with `Skip`, so a path that drops the setting is caught.
    let fresh = world(ended(previous_session()));
    resume(&fresh, Some(BACKUP)).unwrap();
    assert_eq!(
        last_request(&fresh).permission_mode,
        TerminalPermissionMode::Skip
    );

    let reopened = world(ended(previous_session()));
    resume(&reopened, None).unwrap();
    assert!(last_request(&reopened).resume);
    assert_eq!(
        last_request(&reopened).permission_mode,
        TerminalPermissionMode::Skip
    );

    let relaunched = world(previous_session());
    failover(&relaunched).unwrap();
    assert_eq!(
        last_request(&relaunched).permission_mode,
        TerminalPermissionMode::Skip
    );
}
