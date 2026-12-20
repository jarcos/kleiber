use serde::{Deserialize, Serialize};

use crate::application::improvement::record_session_telemetry;
use crate::application::kanban::block_task;
use crate::application::ports::{GateRunner, Notifier, QuotaRepository, TelemetryRepository};
use crate::application::quota::{profiles_with_live_quotas, record_launch_quota};
use crate::application::sessions::{launch_task_session, LaunchTaskInput, SessionUseCaseContext};
use crate::application::verification::verify_and_complete_session;
use crate::domain::gate::GateVerdict;
use crate::domain::orchestrator::BatchPolicy;
use crate::domain::session::{ExecutionMode, SessionStatus};

/// Request payload for running Kleiber's bounded autonomous background orchestrator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchRunRequest {
    pub project_id: Option<String>,
    pub max_tasks: usize,
}

/// Outcome for a single task processed during an autonomous batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchTaskOutcome {
    pub task_id: String,
    pub task_title: String,
    pub session_id: String,
    pub verdict: GateVerdict,
    pub task_closed: bool,
    pub attempts: u8,
    pub blocked_reason: Option<String>,
}

/// Aggregated report returned after a bounded autonomous orchestrator batch finishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchRunReport {
    pub attempted: usize,
    pub closed: usize,
    pub blocked: usize,
    pub outcomes: Vec<BatchTaskOutcome>,
    pub notified: bool,
}

/// Executes a bounded autonomous queue of eligible `Todo` tasks:
/// - Selects prioritized eligible tasks deterministically (0 LLM tokens).
/// - Runs each task in `Orchestrator` mode, verifies `.gate`, and retries at most `MAX_RETRIES_PER_TASK`.
/// - Escalates persistently failing tasks to `AwaitingDecision` instead of retrying forever.
/// - Records telemetry + refreshes self-improvement proposals + sends an `ntfy` mobile alert.
pub fn run_autonomous_batch(
    ctx: &SessionUseCaseContext<'_>,
    quota_repo: &dyn QuotaRepository,
    gate_runner: &dyn GateRunner,
    telemetry_repo: &dyn TelemetryRepository,
    notifier: &dyn Notifier,
    request: &BatchRunRequest,
) -> Result<BatchRunReport, String> {
    let projects = ctx.projects.list()?;
    // Age order, never the manual task-list order, decides unattended picking.
    let all_tasks = ctx.tasks.list_all_by_age()?;
    let selected_ids: Vec<(String, String)> = BatchPolicy::select_batch_tasks(
        &projects,
        &all_tasks,
        request.project_id.as_deref(),
        request.max_tasks,
    )
    .into_iter()
    .map(|t| (t.id().to_string(), t.title().to_string()))
    .collect();

    let mut outcomes = Vec::new();
    let mut closed = 0usize;
    let mut blocked = 0usize;

    for (task_id, task_title) in selected_ids {
        let mut attempts = 0u8;
        let mut final_session_id = String::new();
        let mut final_verdict = GateVerdict::Failed;
        let mut task_closed = false;
        let mut last_failure: Option<String> = None;

        while attempts < BatchPolicy::MAX_RETRIES_PER_TASK {
            attempts += 1;
            let live_profiles = profiles_with_live_quotas(quota_repo, ctx.providers)?;
            let live_ctx = SessionUseCaseContext {
                providers: &live_profiles,
                ..*ctx
            };

            let task = ctx
                .tasks
                .find_by_id(&task_id)?
                .ok_or_else(|| format!("task '{task_id}' disappeared during batch"))?;

            let session = launch_task_session(
                &live_ctx,
                &LaunchTaskInput {
                    task_id: task_id.clone(),
                    mode: ExecutionMode::Orchestrator,
                    required_capabilities: vec![],
                    provider_override: None,
                    initial_message: None,
                    resume: false,
                },
            )?;
            record_launch_quota(
                quota_repo,
                ctx.providers,
                &session.provider_id,
                task.complexity(),
                session.status == SessionStatus::RateLimited,
            )?;

            let verification = verify_and_complete_session(
                ctx.projects,
                ctx.tasks,
                ctx.sessions,
                ctx.memory,
                gate_runner,
                &session.id,
            )?;

            final_session_id = session.id.clone();
            final_verdict = verification.evaluation.verdict;
            task_closed = verification.task_closed;

            let failure_reason = if task_closed {
                None
            } else {
                Some(verification.evaluation.tail_output.clone())
            };
            last_failure = failure_reason.clone();

            record_session_telemetry(
                telemetry_repo,
                &session,
                task.complexity(),
                final_verdict,
                failure_reason,
            )?;

            if task_closed {
                closed += 1;
                break;
            }
        }

        let blocked_reason = if task_closed {
            None
        } else {
            let reason = format!(
                "Autonomous batch reached {attempts} failed gate attempts: {}",
                last_failure
                    .as_deref()
                    .unwrap_or("gate returned non-zero exit code")
            );
            block_task(ctx.tasks, &task_id, &reason)?;
            blocked += 1;
            Some(reason)
        };

        outcomes.push(BatchTaskOutcome {
            task_id,
            task_title,
            session_id: final_session_id,
            verdict: final_verdict,
            task_closed,
            attempts,
            blocked_reason,
        });
    }

    let attempted = outcomes.len();
    let notified = if attempted > 0 {
        let priority = if blocked > 0 { "high" } else { "default" };
        let body = format!(
            "Processed {attempted} task(s): {closed} closed green, {blocked} awaiting human decision."
        );
        notifier
            .notify("Kleiber Autonomous Batch", &body, priority)
            .unwrap_or(false)
    } else {
        false
    };

    Ok(BatchRunReport {
        attempted,
        closed,
        blocked,
        outcomes,
        notified,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::application::ports::{
        AgentCommandSpec, AgentRunner, MemoryStore, ProjectRepository, RunnerResolver,
        SessionLogStore, SessionOutcome, SessionRepository, SessionRequest, TaskRepository,
    };
    use crate::domain::gate::GateEvaluation;
    use crate::domain::mcp::ZeroBloatMcpSelector;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::quota::QuotaState;
    use crate::domain::routing::{ProviderKind, ProviderProfile, TaskComplexity};
    use crate::domain::session::{SessionLogEntry, SessionRecord};
    use crate::domain::task::{KanbanStatus, NewTaskInput, Task, TaskPriority};
    use crate::domain::telemetry::{ImprovementProposal, TelemetryRecord};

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

    struct FakeTasks(Mutex<Vec<Task>>);
    impl TaskRepository for FakeTasks {
        fn list_all(&self) -> Result<Vec<Task>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn list_by_project(&self, pid: &str) -> Result<Vec<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|t| t.project_id() == pid)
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

    struct FakeSessions(Mutex<Vec<SessionRecord>>);
    impl SessionRepository for FakeSessions {
        fn list(&self, _: Option<&str>) -> Result<Vec<SessionRecord>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String> {
            Ok(self.0.lock().unwrap().iter().find(|s| s.id == id).cloned())
        }
        fn save(&self, r: &SessionRecord) -> Result<(), String> {
            let mut g = self.0.lock().unwrap();
            g.retain(|s| s.id != r.id);
            g.push(r.clone());
            Ok(())
        }
    }

    struct FakeQuota(Mutex<HashMap<String, QuotaState>>);
    impl QuotaRepository for FakeQuota {
        fn list(&self) -> Result<Vec<QuotaState>, String> {
            Ok(self.0.lock().unwrap().values().cloned().collect())
        }
        fn find_by_provider(&self, id: &str) -> Result<Option<QuotaState>, String> {
            Ok(self.0.lock().unwrap().get(id).cloned())
        }
        fn save(&self, state: &QuotaState) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .insert(state.provider_id.clone(), state.clone());
            Ok(())
        }
    }

    struct FakeTelemetry {
        records: Mutex<Vec<TelemetryRecord>>,
        proposals: Mutex<Vec<ImprovementProposal>>,
    }
    impl TelemetryRepository for FakeTelemetry {
        fn list_telemetry(&self) -> Result<Vec<TelemetryRecord>, String> {
            Ok(self.records.lock().unwrap().clone())
        }
        fn save_telemetry(&self, r: &TelemetryRecord) -> Result<(), String> {
            self.records.lock().unwrap().push(r.clone());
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
        fn save_proposal(&self, p: &ImprovementProposal) -> Result<(), String> {
            let mut g = self.proposals.lock().unwrap();
            g.retain(|item| item.id != p.id);
            g.push(p.clone());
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

    struct FakeLogs;
    impl SessionLogStore for FakeLogs {
        fn log_path_for(&self, id: &str) -> String {
            format!("{id}.jsonl")
        }
        fn append(&self, _: &str, _: &SessionLogEntry) -> Result<(), String> {
            Ok(())
        }
        fn read_recent(&self, _: &str, _: usize) -> Result<Vec<SessionLogEntry>, String> {
            Ok(vec![])
        }
    }

    struct FakeRunner;
    impl AgentRunner for FakeRunner {
        fn provider_kind(&self) -> ProviderKind {
            ProviderKind::AgyCli
        }
        fn build_command(&self, req: &SessionRequest) -> Result<AgentCommandSpec, String> {
            Ok(AgentCommandSpec {
                program: "agy".into(),
                args: vec![],
                env: vec![],
                working_dir: req.working_dir.clone(),
                command_preview: "agy".into(),
            })
        }
        fn launch_session(&self, _: &SessionRequest) -> Result<SessionOutcome, String> {
            Ok(SessionOutcome {
                status: SessionStatus::Completed,
                exit_code: Some(0),
                tmux_session: None,
                output_summary: "Finished step".into(),
                raw_lines: vec!["done".into()],
            })
        }
    }

    struct FakeResolver(FakeRunner);
    impl RunnerResolver for FakeResolver {
        fn resolve(&self, _: &ProviderKind) -> Result<&dyn AgentRunner, String> {
            Ok(&self.0)
        }
    }

    struct FakeGate(GateVerdict);
    impl GateRunner for FakeGate {
        fn detect_gate_command(&self, _: &str) -> Option<String> {
            Some("sh .gate".into())
        }
        fn run_gate(&self, _: &str, cmd: &str) -> Result<GateEvaluation, String> {
            Ok(GateEvaluation {
                verdict: self.0,
                command: Some(cmd.to_string()),
                exit_code: Some(if self.0 == GateVerdict::Passed { 0 } else { 1 }),
                tail_output: if self.0 == GateVerdict::Passed {
                    "GREEN".into()
                } else {
                    "lint failure".into()
                },
            })
        }
    }

    struct FakeNotifier(Mutex<Vec<String>>);
    impl Notifier for FakeNotifier {
        fn notify(&self, title: &str, msg: &str, _: &str) -> Result<bool, String> {
            self.0.lock().unwrap().push(format!("{title}: {msg}"));
            Ok(true)
        }
    }

    #[test]
    fn runs_bounded_batch_closing_green_tasks_and_escalating_red_tasks_to_human() {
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
            external_code: None,
            title: "Autonomous task".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();

        let profiles = ProviderProfile::default_reference_profiles();
        let mcps = ZeroBloatMcpSelector::default_catalog();
        let resolver = FakeResolver(FakeRunner);

        // Case 1: Gate passes -> task closes on attempt 1 + ntfy notified
        let projects = FakeProjects(vec![project.clone()]);
        let tasks = FakeTasks(Mutex::new(vec![task.clone()]));
        let sessions = FakeSessions(Mutex::new(vec![]));
        let quota = FakeQuota(Mutex::new(HashMap::new()));
        let telemetry = FakeTelemetry {
            records: Mutex::new(vec![]),
            proposals: Mutex::new(vec![]),
        };
        let memory = FakeMemory(Mutex::new("# MEMORY.md\n".into()));
        let notifier = FakeNotifier(Mutex::new(vec![]));
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &FakeLogs,
            runners: &resolver,
            providers: &profiles,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: true,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        let green = run_autonomous_batch(
            &ctx,
            &quota,
            &FakeGate(GateVerdict::Passed),
            &telemetry,
            &notifier,
            &BatchRunRequest {
                project_id: None,
                max_tasks: 2,
            },
        )
        .unwrap();
        assert_eq!(green.attempted, 1);
        assert_eq!(green.closed, 1);
        assert_eq!(green.blocked, 0);
        assert!(green.notified);
        assert_eq!(telemetry.list_telemetry().unwrap().len(), 1);

        // Case 2: Gate fails repeatedly -> capped at MAX_RETRIES_PER_TASK and escalated to AwaitingDecision
        let tasks_red = FakeTasks(Mutex::new(vec![task]));
        let sessions_red = FakeSessions(Mutex::new(vec![]));
        let telemetry_red = FakeTelemetry {
            records: Mutex::new(vec![]),
            proposals: Mutex::new(vec![]),
        };
        let ctx_red = SessionUseCaseContext {
            tasks: &tasks_red,
            sessions: &sessions_red,
            ..ctx
        };
        let red = run_autonomous_batch(
            &ctx_red,
            &quota,
            &FakeGate(GateVerdict::Failed),
            &telemetry_red,
            &notifier,
            &BatchRunRequest {
                project_id: Some("p1".into()),
                max_tasks: 1,
            },
        )
        .unwrap();
        assert_eq!(red.blocked, 1);
        assert_eq!(red.outcomes[0].attempts, BatchPolicy::MAX_RETRIES_PER_TASK);
        assert_eq!(
            tasks_red.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::AwaitingDecision
        );
        assert!(!telemetry_red.list_proposals().unwrap().is_empty());

        // Case 3: No eligible tasks -> returns 0 attempted without sending spam notification
        let empty = run_autonomous_batch(
            &ctx_red,
            &quota,
            &FakeGate(GateVerdict::Passed),
            &telemetry_red,
            &notifier,
            &BatchRunRequest {
                project_id: None,
                max_tasks: 2,
            },
        )
        .unwrap();
        assert_eq!(empty.attempted, 0);
        assert!(!empty.notified);

        // Case 4: Project has a Running Conductor session -> batch rejects Orchestrator launch.
        let task_busy = Task::new(NewTaskInput {
            id: "t-todo".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Queued task".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let tasks_busy = FakeTasks(Mutex::new(vec![task_busy]));
        let sessions_busy = FakeSessions(Mutex::new(vec![SessionRecord {
            id: "s-cond-live".into(),
            project_id: "p1".into(),
            task_id: "t-other".into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: crate::domain::routing::ModelEffort::Medium,
            mode: ExecutionMode::Conductor,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 0,
            rtk_enabled: true,
            log_path: "s-cond-live.jsonl".into(),
            tmux_session: Some("kleiber-s-cond-live".into()),
            command_preview: "claude".into(),
            started_at_unix: 100,
            finished_at_unix: None,
            exit_code: None,
            output_summary: "Running".into(),
            worktree_path: None,
        }]));
        let ctx_busy = SessionUseCaseContext {
            tasks: &tasks_busy,
            sessions: &sessions_busy,
            ..ctx
        };
        let busy_err = run_autonomous_batch(
            &ctx_busy,
            &quota,
            &FakeGate(GateVerdict::Passed),
            &telemetry_red,
            &notifier,
            &BatchRunRequest {
                project_id: Some("p1".into()),
                max_tasks: 1,
            },
        )
        .unwrap_err();
        assert!(busy_err.contains("Orchestrator"));
    }
}
