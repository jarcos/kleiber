use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::attachment::TaskAttachment;
use crate::domain::routing::TaskComplexity;

/// Canonical columns of Kleiber's unified Kanban board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KanbanStatus {
    Backlog,
    Todo,
    InProgress,
    AwaitingDecision,
    Verification,
    Done,
}

/// Relative task priority on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPriority {
    High,
    Medium,
    Low,
}

/// How a task reached Done. Tasks closed before this was recorded, or imported already
/// finished, have none: nothing is known about their verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskCompletion {
    /// The verification gate ran and passed.
    GatePassed,
    /// Verification was requested, but the project has no gate to run.
    NoGate,
    /// Someone marked the task Done without running a gate.
    Manual,
}

/// Domain invariant errors for Kanban tasks.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TaskError {
    #[error("task id cannot be empty")]
    EmptyId,
    #[error("project id cannot be empty")]
    EmptyProjectId,
    #[error("task title cannot be empty")]
    EmptyTitle,
    #[error("blocker reason cannot be empty")]
    EmptyBlockerReason,
    #[error("task '{id}' cannot depend on itself")]
    SelfDependency { id: String },
    #[error("task '{id}' has unfinished dependencies: {pending:?}")]
    UnfinishedDependencies { id: String, pending: Vec<String> },
}

/// Entity representing a unified Kanban card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    id: String,
    project_id: String,
    external_code: Option<String>,
    title: String,
    description: String,
    status: KanbanStatus,
    priority: TaskPriority,
    complexity: TaskComplexity,
    verification_command: Option<String>,
    depends_on: Vec<String>,
    blocked_by: Option<String>,
    #[serde(default)]
    attachments: Vec<TaskAttachment>,
    #[serde(default)]
    completion: Option<TaskCompletion>,
}

/// Validated input payload to construct a new task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewTaskInput {
    pub id: String,
    pub project_id: String,
    pub external_code: Option<String>,
    pub title: String,
    pub description: String,
    pub status: KanbanStatus,
    pub priority: TaskPriority,
    pub complexity: TaskComplexity,
    pub verification_command: Option<String>,
    pub depends_on: Vec<String>,
    pub blocked_by: Option<String>,
}

impl Task {
    pub fn new(input: NewTaskInput) -> Result<Self, TaskError> {
        let id = input.id.trim().to_string();
        if id.is_empty() {
            return Err(TaskError::EmptyId);
        }

        let project_id = input.project_id.trim().to_string();
        if project_id.is_empty() {
            return Err(TaskError::EmptyProjectId);
        }

        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(TaskError::EmptyTitle);
        }

        let depends_on: Vec<String> = input
            .depends_on
            .into_iter()
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty())
            .collect();

        let external_code = input
            .external_code
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());

        // Dependencies may name either the internal id or the external code.
        if depends_on
            .iter()
            .any(|dep| dep == &id || Some(dep) == external_code.as_ref())
        {
            return Err(TaskError::SelfDependency { id });
        }

        let blocked_by = input
            .blocked_by
            .map(|b| b.trim().to_string())
            .filter(|b| !b.is_empty());

        let status = if blocked_by.is_some() && input.status != KanbanStatus::Done {
            KanbanStatus::AwaitingDecision
        } else {
            input.status
        };

        Ok(Self {
            id,
            project_id,
            external_code,
            title,
            description: input.description.trim().to_string(),
            status,
            priority: input.priority,
            complexity: input.complexity,
            verification_command: input
                .verification_command
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty()),
            depends_on,
            blocked_by,
            attachments: Vec::new(),
            completion: None,
        })
    }

    pub fn completion(&self) -> Option<TaskCompletion> {
        self.completion
    }

    /// Restores the persisted completion evidence of a finished task.
    pub fn with_completion(mut self, completion: Option<TaskCompletion>) -> Self {
        self.completion = completion.filter(|_| self.is_done());
        self
    }

    /// Moves the task to Done recording how it was verified.
    pub fn complete(
        &mut self,
        completion: TaskCompletion,
        done_ids: &HashSet<String>,
    ) -> Result<(), TaskError> {
        self.move_to(KanbanStatus::Done, done_ids)?;
        self.completion = Some(completion);
        Ok(())
    }

    pub fn attachments(&self) -> &[TaskAttachment] {
        &self.attachments
    }

    /// Adds images the policy already accepted.
    pub fn attach(&mut self, attachments: Vec<TaskAttachment>) {
        self.attachments.extend(attachments);
    }

    /// Drops the image stored at `stored_path`, returning it when the task had it.
    pub fn detach(&mut self, stored_path: &str) -> Option<TaskAttachment> {
        let index = self
            .attachments
            .iter()
            .position(|a| a.stored_path == stored_path)?;
        Some(self.attachments.remove(index))
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    pub fn external_code(&self) -> Option<&str> {
        self.external_code.as_deref()
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn status(&self) -> KanbanStatus {
        self.status
    }

    pub fn priority(&self) -> TaskPriority {
        self.priority
    }

    pub fn complexity(&self) -> TaskComplexity {
        self.complexity
    }

    pub fn verification_command(&self) -> Option<&str> {
        self.verification_command.as_deref()
    }

    pub fn depends_on(&self) -> &[String] {
        &self.depends_on
    }

    pub fn blocked_by(&self) -> Option<&str> {
        self.blocked_by.as_deref()
    }

    pub fn is_done(&self) -> bool {
        self.status == KanbanStatus::Done
    }

    pub fn is_blocked(&self) -> bool {
        self.blocked_by.is_some()
    }

    pub fn move_to(
        &mut self,
        next_status: KanbanStatus,
        done_ids: &HashSet<String>,
    ) -> Result<(), TaskError> {
        if matches!(
            next_status,
            KanbanStatus::InProgress | KanbanStatus::Verification | KanbanStatus::Done
        ) {
            let pending: Vec<String> = self
                .depends_on
                .iter()
                .filter(|dep| !done_ids.contains(dep.as_str()))
                .cloned()
                .collect();
            if !pending.is_empty() {
                return Err(TaskError::UnfinishedDependencies {
                    id: self.id.clone(),
                    pending,
                });
            }
        }
        if next_status == KanbanStatus::Done {
            self.blocked_by = None;
            if !self.is_done() {
                self.completion = Some(TaskCompletion::Manual);
            }
        } else {
            self.completion = None;
        }
        self.status = next_status;
        Ok(())
    }

    pub fn block(&mut self, reason: impl Into<String>) -> Result<(), TaskError> {
        let clean = reason.into().trim().to_string();
        if clean.is_empty() {
            return Err(TaskError::EmptyBlockerReason);
        }
        self.blocked_by = Some(clean);
        self.status = KanbanStatus::AwaitingDecision;
        self.completion = None;
        Ok(())
    }

    pub fn unblock(&mut self) {
        self.blocked_by = None;
        if self.status == KanbanStatus::AwaitingDecision {
            self.status = KanbanStatus::Todo;
        }
    }

    /// Returns true if the task can be started right now (Todo, unblocked, dependencies done).
    pub fn is_eligible(&self, done_ids: &HashSet<String>) -> bool {
        self.status == KanbanStatus::Todo
            && !self.is_blocked()
            && self
                .depends_on
                .iter()
                .all(|dep| done_ids.contains(dep.as_str()))
    }
}

/// Domain service selecting ready-to-run tasks ordered by priority.
pub struct EligibleTaskSelector;

impl EligibleTaskSelector {
    pub fn select(tasks: &[Task]) -> Vec<&Task> {
        let mut eligible: Vec<&Task> = Self::eligible_with_indices(tasks)
            .map(|(_, task)| task)
            .collect();
        eligible.sort_by_key(|t| t.priority());
        eligible
    }

    /// Preserves the original task indices for callers that rank by age.
    pub(crate) fn eligible_with_indices(tasks: &[Task]) -> impl Iterator<Item = (usize, &Task)> {
        let mut done_by_project: HashMap<&str, HashSet<String>> = HashMap::new();
        for task in tasks.iter().filter(|t| t.is_done()) {
            let done_ids = done_by_project.entry(task.project_id()).or_default();
            done_ids.insert(task.id().to_string());
            if let Some(code) = task.external_code() {
                done_ids.insert(code.to_string());
            }
        }

        let empty = HashSet::new();
        tasks.iter().enumerate().filter(move |(_, task)| {
            let done_ids = done_by_project.get(task.project_id()).unwrap_or(&empty);
            task.is_eligible(done_ids)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_dependency_on_its_own_external_code() {
        let mut input = base_input("demo-loop", "Loop");
        input.external_code = Some(" loop ".into());
        input.depends_on = vec!["loop".into()];
        assert_eq!(
            Task::new(input),
            Err(TaskError::SelfDependency {
                id: "demo-loop".into()
            })
        );
    }

    #[test]
    fn remembers_how_a_task_was_completed() {
        let none = HashSet::new();
        let mut task = Task::new(base_input("t1", "Task")).unwrap();
        assert_eq!(task.completion(), None);
        task.move_to(KanbanStatus::Done, &none).unwrap();
        assert_eq!(task.completion(), Some(TaskCompletion::Manual));

        task.move_to(KanbanStatus::Todo, &none).unwrap();
        assert_eq!(task.completion(), None);
        task.complete(TaskCompletion::GatePassed, &none).unwrap();
        task.move_to(KanbanStatus::Done, &none).unwrap();
        assert_eq!(task.completion(), Some(TaskCompletion::GatePassed));
        task.block("reopened").unwrap();
        assert_eq!(task.completion(), None);

        let open = Task::new(base_input("t2", "Open"))
            .unwrap()
            .with_completion(Some(TaskCompletion::NoGate));
        assert_eq!(open.completion(), None, "only finished tasks have evidence");
    }

    fn base_input(id: &str, title: &str) -> NewTaskInput {
        NewTaskInput {
            id: id.to_string(),
            project_id: "proj-1".to_string(),
            external_code: None,
            title: title.to_string(),
            description: "Sample task".to_string(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Standard,
            verification_command: Some("sh .gate".to_string()),
            depends_on: vec![],
            blocked_by: None,
        }
    }

    #[test]
    fn validates_invariants_on_creation() {
        assert_eq!(Task::new(base_input(" ", "Valid")), Err(TaskError::EmptyId));

        let mut no_proj = base_input("t1", "Valid");
        no_proj.project_id = " ".into();
        assert_eq!(Task::new(no_proj), Err(TaskError::EmptyProjectId));

        assert_eq!(Task::new(base_input("t1", " ")), Err(TaskError::EmptyTitle));

        let mut self_dep = base_input("t1", "Cycle");
        self_dep.depends_on = vec!["t1".into()];
        assert_eq!(
            Task::new(self_dep),
            Err(TaskError::SelfDependency { id: "t1".into() })
        );
    }

    #[test]
    fn handles_human_blocker_lifecycle() {
        let mut input = base_input("t1", "Choose provider");
        input.blocked_by = Some("Waiting for API decision".into());

        let mut task = Task::new(input).unwrap();
        assert_eq!(task.status(), KanbanStatus::AwaitingDecision);
        assert!(task.is_blocked());
        assert_eq!(task.blocked_by(), Some("Waiting for API decision"));

        task.unblock();
        assert!(!task.is_blocked());
        assert_eq!(task.status(), KanbanStatus::Todo);

        assert_eq!(task.block("  "), Err(TaskError::EmptyBlockerReason));
        task.block("Needs review").unwrap();
        assert_eq!(task.status(), KanbanStatus::AwaitingDecision);
    }

    #[test]
    fn enforces_dependency_completion_before_progress() {
        let mut input = base_input("t2", "Build endpoint");
        input.depends_on = vec!["t1".into()];
        let mut task = Task::new(input).unwrap();

        assert_eq!(
            task.move_to(KanbanStatus::InProgress, &HashSet::new()),
            Err(TaskError::UnfinishedDependencies {
                id: "t2".into(),
                pending: vec!["t1".into()]
            })
        );

        let done = HashSet::from(["t1".to_string()]);
        task.move_to(KanbanStatus::InProgress, &done).unwrap();
        assert_eq!(task.status(), KanbanStatus::InProgress);

        task.move_to(KanbanStatus::Done, &done).unwrap();
        assert!(task.is_done());
        assert!(!task.is_blocked());
    }

    #[test]
    fn selects_eligible_tasks_sorted_by_priority_respecting_external_codes() {
        let mut t1 = base_input("uuid-1", "Done base");
        t1.external_code = Some("k1".into());
        t1.status = KanbanStatus::Done;

        let mut t2 = base_input("uuid-2", "Low priority ready");
        t2.priority = TaskPriority::Low;
        t2.depends_on = vec!["k1".into()];

        let mut t3 = base_input("uuid-3", "High priority ready");
        t3.priority = TaskPriority::High;

        let mut t4 = base_input("uuid-4", "Blocked by dependency");
        t4.priority = TaskPriority::High;
        t4.depends_on = vec!["k99".into()];

        let tasks = vec![
            Task::new(t1).unwrap(),
            Task::new(t2).unwrap(),
            Task::new(t3).unwrap(),
            Task::new(t4).unwrap(),
        ];

        let ids: Vec<&str> = EligibleTaskSelector::select(&tasks)
            .into_iter()
            .map(|t| t.id())
            .collect();
        assert_eq!(ids, vec!["uuid-3", "uuid-2"]);
    }

    #[test]
    fn attaches_and_detaches_images_by_stored_path() {
        let mut task = Task::new(base_input("t1", "With images")).unwrap();
        assert!(task.attachments().is_empty());
        let image = |name: &str, path: &str| TaskAttachment {
            file_name: name.into(),
            mime_type: "image/png".into(),
            size_bytes: 1,
            stored_path: path.into(),
        };
        task.attach(vec![
            image("a.png", "t1/01-a.png"),
            image("b.png", "t1/02-b.png"),
        ]);
        assert_eq!(task.attachments().len(), 2);

        assert_eq!(task.detach("t1/09-missing.png"), None);
        let removed = task.detach("t1/01-a.png").unwrap();
        assert_eq!(removed.file_name, "a.png");
        assert_eq!(task.attachments().len(), 1);
        assert_eq!(task.attachments()[0].file_name, "b.png");
    }
}
