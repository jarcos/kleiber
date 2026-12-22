use serde::{Deserialize, Serialize};

use crate::application::improvement::record_session_telemetry;
use crate::application::kanban::block_task;
use crate::application::ports::{GateRunner, Notifier, QuotaRepository, TelemetryRepository};
use crate::application::quota::{profiles_with_live_quotas, record_launch_quota};
use crate::application::sessions::{launch_task_session, LaunchTaskInput, SessionUseCaseContext};
use crate::application::verification::verify_and_complete_session;
use crate::application::worktrees::{release_session_worktree, WorktreeRelease};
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
    /// How the last session ended.
    pub session_status: SessionStatus,
    /// `None` when the last session did not complete, so nothing was verified.
    pub verdict: Option<GateVerdict>,
    pub task_closed: bool,
    pub attempts: u8,
    pub blocked_reason: Option<String>,
    pub worktree_release: Option<WorktreeRelease>,
}

/// Aggregated report returned after a bounded autonomous orchestrator batch finishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchRunReport {
    pub attempted: usize,
    pub closed: usize,
    pub blocked: usize,
    pub outcomes: Vec<BatchTaskOutcome>,
    pub notified: bool,
    /// Why the batch ended before reaching every selected task.
    pub stopped_reason: Option<String>,
}

/// Executes a bounded autonomous queue of eligible `Todo` tasks:
/// - Selects prioritized eligible tasks deterministically (0 LLM tokens).
/// - Runs each task in `Orchestrator` mode and retries at most `MAX_RETRIES_PER_TASK`.
/// - Verifies `.gate` only after a completed session; rate-limited or failed ones never close a task.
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
    let mut stopped_reason = None;

    'batch: for (task_id, task_title) in selected_ids {
        let mut attempts = 0u8;
        let mut last_session: Option<(String, SessionStatus)> = None;
        let mut final_verdict = None;
        let mut task_closed = false;
        let mut last_failure: Option<String> = None;
        let mut worktree_release = None;

        while attempts < BatchPolicy::MAX_RETRIES_PER_TASK {
            let live_profiles = profiles_with_live_quotas(quota_repo, ctx.providers)?;
            let live_ctx = SessionUseCaseContext {
                providers: &live_profiles,
                ..*ctx
            };

            let task = ctx
                .tasks
                .find_by_id(&task_id)?
                .ok_or_else(|| format!("task '{task_id}' disappeared during batch"))?;

            let launched = launch_task_session(
                &live_ctx,
                &LaunchTaskInput {
                    task_id: task_id.clone(),
                    mode: ExecutionMode::Orchestrator,
                    required_capabilities: vec![],
                    provider_override: None,
                    initial_message: None,
                    resume: false,
                },
            );
            let session = match launched {
                Ok(session) => session,
                // A retry that cannot start keeps the outcome of the session that did run.
                Err(error) => match last_failure.as_mut() {
                    Some(reason) => {
                        reason.push_str(&format!(" Retry could not launch: {error}"));
                        break;
                    }
                    None if outcomes.is_empty() => return Err(error),
                    None => {
                        stopped_reason = Some(error);
                        break 'batch;
                    }
                },
            };
            attempts += 1;
            last_session = Some((session.id.clone(), session.status));
            record_launch_quota(
                quota_repo,
                ctx.providers,
                &session.provider_id,
                task.complexity(),
                session.status == SessionStatus::RateLimited,
            )?;

            if session.status != SessionStatus::Completed {
                let cause = match session.status {
                    SessionStatus::RateLimited => "rate limit hit",
                    SessionStatus::Failed => "session failed",
                    _ => "session did not finish",
                };
                final_verdict = None;
                last_failure = Some(format!("{cause}: {}", session.output_summary));
                continue;
            }

            let verification = verify_and_complete_session(
                ctx.projects,
                ctx.tasks,
                ctx.sessions,
                ctx.memory,
                gate_runner,
                &session.id,
            )?;

            let verdict = verification.evaluation.verdict;
            final_verdict = Some(verdict);
            task_closed = verification.task_closed;

            let failure_reason = if task_closed {
                None
            } else {
                Some(verification.evaluation.tail_output.clone())
            };
            last_failure = failure_reason
                .as_ref()
                .map(|tail| format!("verification failed: {tail}"));

            record_session_telemetry(
                telemetry_repo,
                &session,
                task.complexity(),
                verdict,
                failure_reason,
            )?;

            if task_closed {
                if let Some(worktrees) = ctx.worktrees {
                    worktree_release =
                        release_session_worktree(ctx.projects, worktrees, &session, true)?;
                }
                closed += 1;
                break;
            }
        }

        let Some((session_id, session_status)) = last_session else {
            continue;
        };
        let blocked_reason = if task_closed {
            None
        } else {
            let reason = format!(
                "Autonomous batch stopped after {attempts} unsuccessful attempt(s): {}",
                last_failure.as_deref().unwrap_or("no result")
            );
            block_task(ctx.tasks, &task_id, &reason)?;
            blocked += 1;
            Some(reason)
        };

        outcomes.push(BatchTaskOutcome {
            task_id,
            task_title,
            session_id,
            session_status,
            verdict: final_verdict,
            task_closed,
            attempts,
            blocked_reason,
            worktree_release,
        });
    }

    let attempted = outcomes.len();
    let notified = if attempted > 0 {
        let priority = if blocked > 0 { "high" } else { "default" };
        let mut body = format!(
            "Processed {attempted} task(s): {closed} closed green, {blocked} awaiting human decision."
        );
        if let Some(reason) = &stopped_reason {
            body.push_str(&format!(" Batch stopped early: {reason}"));
        }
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
        stopped_reason,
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

    #[derive(Default)]
    struct FakeWorktrees(Mutex<Vec<String>>);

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
            path: &str,
            _: &str,
        ) -> Result<crate::domain::worktree::WorktreeStatus, String> {
            self.0.lock().unwrap().push(format!("status {path}"));
            Ok(crate::domain::worktree::WorktreeStatus {
                has_uncommitted_changes: false,
                commits_ahead: 1,
            })
        }
        fn fast_forward(&self, _: &str, branch: &str) -> Result<bool, String> {
            self.0.lock().unwrap().push(format!("merge {branch}"));
            Ok(true)
        }
        fn remove(&self, _: &str, path: &str, branch: Option<&str>) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .push(format!("remove {path} {}", branch.unwrap()));
            Ok(())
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

        // A concurrent Git session can run in isolation; a closed task releases that worktree.
        let worktrees = FakeWorktrees::default();
        let isolated = SessionUseCaseContext {
            worktrees: Some(&worktrees),
            ..ctx_busy
        };
        let report = run_autonomous_batch(
            &isolated,
            &quota,
            &FakeGate(GateVerdict::Passed),
            &telemetry,
            &notifier,
            &BatchRunRequest {
                project_id: Some("p1".into()),
                max_tasks: 1,
            },
        )
        .unwrap();
        assert_eq!(report.closed, 1);
        assert!(report.outcomes[0].worktree_release.as_ref().unwrap().merged);
        assert_eq!(
            *worktrees.0.lock().unwrap(),
            vec![
                "status /wt/p1/t-todo",
                "merge kleiber/t-todo",
                "remove /wt/p1/t-todo kleiber/t-todo",
            ]
        );
    }

    /// Replays the listed session statuses, repeating the last one.
    struct ScriptedRunner(Mutex<Vec<SessionStatus>>);
    impl AgentRunner for ScriptedRunner {
        fn provider_kind(&self) -> ProviderKind {
            ProviderKind::AgyCli
        }
        fn build_command(&self, req: &SessionRequest) -> Result<AgentCommandSpec, String> {
            FakeRunner.build_command(req)
        }
        fn launch_session(&self, _: &SessionRequest) -> Result<SessionOutcome, String> {
            let mut script = self.0.lock().unwrap();
            let status = if script.len() > 1 {
                script.remove(0)
            } else {
                script[0]
            };
            Ok(SessionOutcome {
                status,
                exit_code: Some(i32::from(status != SessionStatus::Completed)),
                tmux_session: None,
                output_summary: "Agent stopped".into(),
                raw_lines: vec![],
            })
        }
    }

    struct ScriptedResolver(ScriptedRunner);
    impl RunnerResolver for ScriptedResolver {
        fn resolve(&self, _: &ProviderKind) -> Result<&dyn AgentRunner, String> {
            Ok(&self.0)
        }
    }

    struct NoGate;
    impl GateRunner for NoGate {
        fn detect_gate_command(&self, _: &str) -> Option<String> {
            None
        }
        fn run_gate(&self, _: &str, _: &str) -> Result<GateEvaluation, String> {
            Err("no gate should run".into())
        }
    }

    struct BatchRun {
        report: BatchRunReport,
        tasks: FakeTasks,
        sessions: FakeSessions,
        telemetry: FakeTelemetry,
    }

    fn run_scripted(
        script: &[SessionStatus],
        profiles: &[ProviderProfile],
        task_ids: &[&str],
    ) -> BatchRun {
        let projects = FakeProjects(vec![Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap()]);
        let tasks = FakeTasks(Mutex::new(
            task_ids
                .iter()
                .map(|id| {
                    Task::new(NewTaskInput {
                        id: (*id).into(),
                        project_id: "p1".into(),
                        external_code: None,
                        title: "Unchecked task".into(),
                        description: String::new(),
                        status: KanbanStatus::Todo,
                        priority: TaskPriority::High,
                        complexity: TaskComplexity::Standard,
                        verification_command: None,
                        depends_on: vec![],
                        blocked_by: None,
                    })
                    .unwrap()
                })
                .collect(),
        ));
        let sessions = FakeSessions(Mutex::new(vec![]));
        let telemetry = FakeTelemetry {
            records: Mutex::new(vec![]),
            proposals: Mutex::new(vec![]),
        };
        let resolver = ScriptedResolver(ScriptedRunner(Mutex::new(script.to_vec())));
        let mcps = ZeroBloatMcpSelector::default_catalog();
        let memory = FakeMemory(Mutex::new("# MEMORY.md\n".into()));
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &memory,
            sessions: &sessions,
            logs: &FakeLogs,
            runners: &resolver,
            providers: profiles,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: true,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };
        let report = run_autonomous_batch(
            &ctx,
            &FakeQuota(Mutex::new(HashMap::new())),
            &NoGate,
            &telemetry,
            &FakeNotifier(Mutex::new(vec![])),
            &BatchRunRequest {
                project_id: None,
                max_tasks: 5,
            },
        )
        .unwrap();
        BatchRun {
            report,
            tasks,
            sessions,
            telemetry,
        }
    }

    fn status_of(tasks: &FakeTasks, id: &str) -> KanbanStatus {
        tasks.find_by_id(id).unwrap().unwrap().status()
    }

    #[test]
    fn unsuccessful_sessions_are_never_verified_and_escalate_with_their_outcome() {
        for (status, label) in [
            (SessionStatus::RateLimited, "rate limit"),
            (SessionStatus::Failed, "session failed"),
        ] {
            let profiles = ProviderProfile::default_reference_profiles();
            let run = run_scripted(&[status], &profiles, &["t1"]);
            let outcome = &run.report.outcomes[0];

            assert_eq!((run.report.closed, run.report.blocked), (0, 1));
            assert!(!outcome.task_closed);
            assert_eq!(outcome.attempts, BatchPolicy::MAX_RETRIES_PER_TASK);
            assert_eq!(outcome.session_status, status);
            assert_eq!(outcome.verdict, None);
            assert!(outcome.blocked_reason.as_ref().unwrap().contains(label));
            assert_eq!(status_of(&run.tasks, "t1"), KanbanStatus::AwaitingDecision);
            assert!(run
                .sessions
                .list(None)
                .unwrap()
                .iter()
                .all(|s| s.status == status));
            assert!(run.telemetry.list_telemetry().unwrap().is_empty());
        }
    }

    #[test]
    fn retries_after_an_unsuccessful_session_and_verifies_only_the_completed_one() {
        let profiles = ProviderProfile::default_reference_profiles();
        let run = run_scripted(
            &[SessionStatus::RateLimited, SessionStatus::Completed],
            &profiles,
            &["t1"],
        );
        let outcome = &run.report.outcomes[0];

        assert_eq!(outcome.attempts, 2);
        assert_eq!(outcome.session_status, SessionStatus::Completed);
        assert_eq!(outcome.verdict, Some(GateVerdict::NotConfigured));
        assert_eq!(status_of(&run.tasks, "t1"), KanbanStatus::Done);
        assert_eq!(run.telemetry.list_telemetry().unwrap().len(), 1);
    }

    #[test]
    fn keeps_the_rate_limit_outcome_when_no_provider_is_left_for_a_retry() {
        let profiles: Vec<ProviderProfile> = ProviderProfile::default_reference_profiles()
            .into_iter()
            .filter(|p| p.kind == ProviderKind::AgyCli)
            .take(1)
            .collect();
        let run = run_scripted(&[SessionStatus::RateLimited], &profiles, &["t1", "t2"]);
        let outcome = &run.report.outcomes[0];

        assert_eq!(run.report.attempted, 1);
        assert!(run.report.stopped_reason.is_some());
        assert_eq!(outcome.attempts, 1);
        assert_eq!(outcome.session_status, SessionStatus::RateLimited);
        let reason = outcome.blocked_reason.as_ref().unwrap();
        assert!(reason.contains("rate limit"));
        assert!(reason.contains("Retry could not launch"));
        assert_eq!(status_of(&run.tasks, "t1"), KanbanStatus::AwaitingDecision);
        assert_eq!(status_of(&run.tasks, "t2"), KanbanStatus::Todo);
    }
}
