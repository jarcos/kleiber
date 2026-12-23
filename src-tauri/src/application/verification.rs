use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::application::kanban::{read_project_memory, save_project_memory};
use crate::application::ports::{
    GateRunner, MemoryStore, ProjectRepository, SessionRepository, TaskRepository,
};
use crate::application::worktrees::WorktreeRelease;
use crate::domain::gate::{CompletionRule, CompletionVerdict, GateEvaluation, GateVerdict};
use crate::domain::handoff::append_milestone_to_memory;
use crate::domain::project::ProjectKind;
use crate::domain::session::SessionStatus;
use crate::domain::task::{KanbanStatus, TaskCompletion};

/// Outcome of verifying a session against the project's deterministic gate (`.gate` / `.puerta`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationOutcome {
    pub session_id: String,
    pub task_id: String,
    pub evaluation: GateEvaluation,
    pub task_closed: bool,
    pub memory_updated: bool,
    /// True when the task was handed to a human because no usable verification exists.
    #[serde(default)]
    pub needs_human_review: bool,
    #[serde(default)]
    pub worktree_releases: Vec<WorktreeRelease>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Manual verification flow: on green (or when no gate exists), marks the task Done.
pub fn verify_and_complete_session(
    projects: &dyn ProjectRepository,
    tasks: &dyn TaskRepository,
    sessions: &dyn SessionRepository,
    memory: &dyn MemoryStore,
    gate_runner: &dyn GateRunner,
    session_id: &str,
) -> Result<VerificationOutcome, String> {
    verify_session(
        projects,
        tasks,
        sessions,
        memory,
        gate_runner,
        session_id,
        CompletionRule::AllowUnverified,
    )
}

/// Runs the objective verification gate for a session, inside its isolated worktree when it has
/// one, and applies `rule`:
/// - Close: marks the task Done, completes the session and appends a `MEMORY.md` milestone
///   (skipped for worktrees, whose branch carries its own `MEMORY.md` update).
/// - Human review: moves the task to Verification without closing it.
/// - Red: never falsely closes the task.
pub fn verify_session(
    projects: &dyn ProjectRepository,
    tasks: &dyn TaskRepository,
    sessions: &dyn SessionRepository,
    memory: &dyn MemoryStore,
    gate_runner: &dyn GateRunner,
    session_id: &str,
    rule: CompletionRule,
) -> Result<VerificationOutcome, String> {
    let mut session = sessions
        .find_by_id(session_id)?
        .ok_or_else(|| format!("session '{session_id}' does not exist"))?;

    let project = projects
        .find_by_id(&session.project_id)?
        .ok_or_else(|| format!("project '{}' does not exist", session.project_id))?;

    let mut task = tasks
        .find_by_id(&session.task_id)?
        .ok_or_else(|| format!("task '{}' does not exist", session.task_id))?;

    let workspace = session
        .worktree_path
        .clone()
        .unwrap_or_else(|| project.relative_path().to_string());

    let command = task
        .verification_command()
        .map(|c| c.to_string())
        .or_else(|| gate_runner.detect_gate_command(&workspace));

    let evaluation = match command {
        Some(cmd) => gate_runner.run_gate(&workspace, &cmd)?,
        None => GateEvaluation {
            verdict: GateVerdict::NotConfigured,
            command: None,
            exit_code: None,
            tail_output: "No .gate or verification command configured.".to_string(),
        },
    };

    let done_ids: HashSet<String> = tasks
        .list_by_project(project.id())?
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

    let is_git = project.kind() == ProjectKind::GitRepository;
    match rule.judge(evaluation.verdict, is_git) {
        CompletionVerdict::Close => {
            let completion = if evaluation.verdict == GateVerdict::Passed {
                TaskCompletion::GatePassed
            } else {
                TaskCompletion::NoGate
            };
            task.complete(completion, &done_ids)
                .map_err(|e| e.to_string())?;
            tasks.save(&task)?;

            session.status = SessionStatus::Completed;
            session.finished_at_unix = Some(now_unix());
            session.exit_code = evaluation.exit_code.or(Some(0));
            let in_worktree = session.worktree_path.is_some();
            session.output_summary = match (evaluation.verdict == GateVerdict::Passed, in_worktree)
            {
                (true, false) => {
                    "Verification gate passed; task closed and MEMORY.md updated.".to_string()
                }
                (true, true) => {
                    "Verification gate passed in the isolated worktree; task closed.".to_string()
                }
                (false, _) => "Task closed (no gate configured) and MEMORY.md updated.".to_string(),
            };
            sessions.save(&session)?;

            if !in_worktree {
                let current_mem = read_project_memory(projects, memory, project.id())?;
                let updated_mem = append_milestone_to_memory(
                    &current_mem.content,
                    task.external_code(),
                    task.title(),
                    &session.provider_name,
                    evaluation.verdict == GateVerdict::Passed,
                );
                save_project_memory(projects, memory, project.id(), &updated_mem)?;
            }

            Ok(VerificationOutcome {
                session_id: session.id,
                task_id: task.id().to_string(),
                evaluation,
                task_closed: true,
                memory_updated: !in_worktree,
                needs_human_review: false,
                worktree_releases: vec![],
            })
        }
        CompletionVerdict::HumanReview => {
            task.move_to(KanbanStatus::Verification, &done_ids)
                .map_err(|e| e.to_string())?;
            tasks.save(&task)?;

            if session.tmux_session.is_none() {
                session.status = SessionStatus::Completed;
                session.finished_at_unix = Some(now_unix());
            }
            session.exit_code = evaluation.exit_code;
            session.output_summary = if is_git {
                "No verification gate configured; task awaits human review.".to_string()
            } else {
                "Non-code workspace; task awaits human review.".to_string()
            };
            sessions.save(&session)?;

            Ok(VerificationOutcome {
                session_id: session.id,
                task_id: task.id().to_string(),
                evaluation,
                task_closed: false,
                memory_updated: false,
                needs_human_review: true,
                worktree_releases: vec![],
            })
        }
        CompletionVerdict::KeepOpen => {
            task.move_to(KanbanStatus::Verification, &done_ids)
                .map_err(|e| e.to_string())?;
            tasks.save(&task)?;

            let keep_live_terminal =
                session.status == SessionStatus::Running && session.tmux_session.is_some();
            if !keep_live_terminal {
                session.status = SessionStatus::Failed;
                session.finished_at_unix = Some(now_unix());
            }
            session.exit_code = evaluation.exit_code;
            session.output_summary = "Verification gate failed; task remains open.".to_string();
            sessions.save(&session)?;

            Ok(VerificationOutcome {
                session_id: session.id,
                task_id: task.id().to_string(),
                evaluation,
                task_closed: false,
                memory_updated: false,
                needs_human_review: false,
                worktree_releases: vec![],
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::routing::{ModelEffort, ProviderKind, TaskComplexity};
    use crate::domain::session::{ExecutionMode, SessionRecord};
    use crate::domain::task::{NewTaskInput, Task, TaskPriority};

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

    struct FakeGate(Option<GateVerdict>);
    impl GateRunner for FakeGate {
        fn detect_gate_command(&self, _: &str) -> Option<String> {
            self.0.map(|_| "sh .gate".into())
        }
        fn run_gate(&self, _: &str, cmd: &str) -> Result<GateEvaluation, String> {
            let verdict = self.0.unwrap_or(GateVerdict::NotConfigured);
            Ok(GateEvaluation {
                verdict,
                command: Some(cmd.to_string()),
                exit_code: Some(if verdict == GateVerdict::Passed { 0 } else { 1 }),
                tail_output: "gate output".into(),
            })
        }
    }

    fn base_state() -> (FakeProjects, FakeTasks, FakeSessions, FakeMemory) {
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
            external_code: Some("k7".into()),
            title: "Ship Phase 3".into(),
            description: String::new(),
            status: KanbanStatus::InProgress,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let session = SessionRecord {
            id: "s1".into(),
            project_id: "p1".into(),
            task_id: "t1".into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: ModelEffort::Medium,
            mode: ExecutionMode::Conductor,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            log_path: "s1.jsonl".into(),
            tmux_session: Some("kleiber-s1".into()),
            command_preview: "claude".into(),
            started_at_unix: 100,
            finished_at_unix: None,
            exit_code: None,
            output_summary: "Active".into(),
            worktree_path: None,
        };
        (
            FakeProjects(vec![project]),
            FakeTasks(Mutex::new(vec![task])),
            FakeSessions(Mutex::new(vec![session])),
            FakeMemory(Mutex::new("# MEMORY.md\n".into())),
        )
    }

    #[test]
    fn closes_task_and_updates_memory_when_gate_passes() {
        let (p, t, s, m) = base_state();
        let out =
            verify_and_complete_session(&p, &t, &s, &m, &FakeGate(Some(GateVerdict::Passed)), "s1")
                .unwrap();
        assert!(out.task_closed);
        assert!(out.memory_updated);
        assert_eq!(
            t.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::Done
        );
        assert!(m.0.lock().unwrap().contains("Ship Phase 3"));
    }

    #[test]
    fn keeps_task_open_and_live_tmux_session_running_when_gate_fails() {
        let (p, t, s, m) = base_state();
        let out =
            verify_and_complete_session(&p, &t, &s, &m, &FakeGate(Some(GateVerdict::Failed)), "s1")
                .unwrap();
        assert!(!out.task_closed);
        assert!(!out.memory_updated);
        assert_eq!(
            t.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::Verification
        );
        // Live interactive Conductor tmux sessions remain attached so the operator can fix the failure.
        assert_eq!(
            s.find_by_id("s1").unwrap().unwrap().status,
            SessionStatus::Running
        );

        // Non-tmux (Orchestrator) sessions still transition to Failed on red gate.
        let mut headless = s.find_by_id("s1").unwrap().unwrap();
        headless.id = "s-headless".into();
        headless.tmux_session = None;
        headless.mode = ExecutionMode::Orchestrator;
        s.save(&headless).unwrap();
        let out2 = verify_and_complete_session(
            &p,
            &t,
            &s,
            &m,
            &FakeGate(Some(GateVerdict::Failed)),
            "s-headless",
        )
        .unwrap();
        assert!(!out2.task_closed);
        assert_eq!(
            s.find_by_id("s-headless").unwrap().unwrap().status,
            SessionStatus::Failed
        );
    }

    #[test]
    fn closes_non_code_project_task_when_no_gate_is_configured() {
        let (p, t, s, m) = base_state();
        let out = verify_and_complete_session(&p, &t, &s, &m, &FakeGate(None), "s1").unwrap();
        assert!(out.task_closed);
        assert_eq!(out.evaluation.verdict, GateVerdict::NotConfigured);
    }

    #[test]
    fn verifying_one_session_leaves_sibling_running_sessions_and_tasks_unchanged() {
        let (p, t, s, m) = base_state();
        let task2 = Task::new(NewTaskInput {
            id: "t2".into(),
            project_id: "p1".into(),
            external_code: Some("k8".into()),
            title: "Concurrent sibling task".into(),
            description: String::new(),
            status: KanbanStatus::InProgress,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        t.save(&task2).unwrap();
        let mut s2 = s.find_by_id("s1").unwrap().unwrap();
        s2.id = "s2".into();
        s2.task_id = "t2".into();
        s2.tmux_session = Some("kleiber-s2".into());
        s.save(&s2).unwrap();

        // Failing gate on s1 leaves t2 InProgress and s2 Running.
        let red =
            verify_and_complete_session(&p, &t, &s, &m, &FakeGate(Some(GateVerdict::Failed)), "s1")
                .unwrap();
        assert!(!red.task_closed);
        assert_eq!(
            t.find_by_id("t2").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );
        assert_eq!(
            s.find_by_id("s2").unwrap().unwrap().status,
            SessionStatus::Running
        );

        // Passing gate on s1 closes only t1 and s1, leaving t2/s2 running and appending only t1 to MEMORY.md.
        let green1 =
            verify_and_complete_session(&p, &t, &s, &m, &FakeGate(Some(GateVerdict::Passed)), "s1")
                .unwrap();
        assert!(green1.task_closed);
        assert_eq!(
            t.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::Done
        );
        assert_eq!(
            s.find_by_id("s1").unwrap().unwrap().status,
            SessionStatus::Completed
        );
        assert_eq!(
            t.find_by_id("t2").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );
        assert_eq!(
            s.find_by_id("s2").unwrap().unwrap().status,
            SessionStatus::Running
        );
        let mem_after_s1 = m.0.lock().unwrap().clone();
        assert!(mem_after_s1.contains("Ship Phase 3"));
        assert!(!mem_after_s1.contains("Concurrent sibling task"));

        // Later verifying s2 appends t2 without erasing t1's milestone.
        let green2 =
            verify_and_complete_session(&p, &t, &s, &m, &FakeGate(Some(GateVerdict::Passed)), "s2")
                .unwrap();
        assert!(green2.task_closed);
        let mem_after_s2 = m.0.lock().unwrap().clone();
        assert!(mem_after_s2.contains("Ship Phase 3"));
        assert!(mem_after_s2.contains("Concurrent sibling task"));
    }
    struct RecordingGate(Mutex<Vec<String>>);
    impl GateRunner for RecordingGate {
        fn detect_gate_command(&self, path: &str) -> Option<String> {
            self.0.lock().unwrap().push(format!("detect:{path}"));
            Some("sh .gate".into())
        }
        fn run_gate(&self, path: &str, cmd: &str) -> Result<GateEvaluation, String> {
            self.0.lock().unwrap().push(format!("run:{path}"));
            Ok(GateEvaluation {
                verdict: GateVerdict::Passed,
                command: Some(cmd.to_string()),
                exit_code: Some(0),
                tail_output: "GREEN".into(),
            })
        }
    }

    #[test]
    fn runs_the_gate_inside_the_session_worktree_and_leaves_memory_to_the_branch() {
        let (p, t, s, m) = base_state();
        let mut session = s.find_by_id("s1").unwrap().unwrap();
        session.worktree_path = Some("/wt/p1/t1".into());
        s.save(&session).unwrap();
        let gate = RecordingGate(Mutex::new(vec![]));

        let out = verify_and_complete_session(&p, &t, &s, &m, &gate, "s1").unwrap();
        assert!(out.task_closed);
        assert!(!out.memory_updated);
        assert_eq!(
            gate.0.lock().unwrap().as_slice(),
            &["detect:/wt/p1/t1".to_string(), "run:/wt/p1/t1".to_string()]
        );
        assert_eq!(m.0.lock().unwrap().as_str(), "# MEMORY.md\n");
    }

    #[test]
    fn strict_rule_sends_unverified_or_non_code_work_to_human_review() {
        let (p, t, s, m) = base_state();
        let mut headless = s.find_by_id("s1").unwrap().unwrap();
        headless.tmux_session = None;
        headless.mode = ExecutionMode::Orchestrator;
        s.save(&headless).unwrap();

        let out = verify_session(
            &p,
            &t,
            &s,
            &m,
            &FakeGate(None),
            "s1",
            CompletionRule::RequireVerifiedGate,
        )
        .unwrap();
        assert!(!out.task_closed);
        assert!(out.needs_human_review);
        assert!(!out.memory_updated);
        assert_eq!(
            t.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::Verification
        );
        let reviewed = s.find_by_id("s1").unwrap().unwrap();
        assert_eq!(reviewed.status, SessionStatus::Completed);
        assert!(reviewed.output_summary.contains("human review"));

        // A green gate in a non-code workspace is never auto-completed under the strict rule.
        let notes = FakeProjects(vec![Project::new(
            "p1",
            "Notes",
            "~/Documents/notes",
            ProjectKind::NonCodeWorkspace,
            ProjectPhase::Active,
        )
        .unwrap()]);
        let green = verify_session(
            &notes,
            &t,
            &s,
            &m,
            &FakeGate(Some(GateVerdict::Passed)),
            "s1",
            CompletionRule::RequireVerifiedGate,
        )
        .unwrap();
        assert!(!green.task_closed);
        assert!(green.needs_human_review);

        // A green gate in a Git repository still closes under the strict rule.
        let closed = verify_session(
            &p,
            &t,
            &s,
            &m,
            &FakeGate(Some(GateVerdict::Passed)),
            "s1",
            CompletionRule::RequireVerifiedGate,
        )
        .unwrap();
        assert!(closed.task_closed);
        assert!(!closed.needs_human_review);
    }
}
