use std::collections::HashSet;

use crate::domain::project::{Project, ProjectPhase};
use crate::domain::task::{EligibleTaskSelector, Task};

/// Deterministic bounds for Kleiber's autonomous background orchestrator (0 LLM tokens).
pub struct BatchPolicy;

impl BatchPolicy {
    pub const MAX_TASKS_PER_BATCH: usize = 5;
    pub const MAX_RETRIES_PER_TASK: u8 = 2;

    pub fn clamp_batch_size(requested: usize) -> usize {
        requested.clamp(1, Self::MAX_TASKS_PER_BATCH)
    }

    /// Selects eligible `Todo` tasks for an autonomous batch, preferring prioritized projects first.
    pub fn select_batch_tasks<'a>(
        projects: &[Project],
        tasks: &'a [Task],
        project_filter: Option<&str>,
        max_tasks: usize,
    ) -> Vec<&'a Task> {
        let limit = Self::clamp_batch_size(max_tasks);
        let prioritized_ids: HashSet<&str> = projects
            .iter()
            .filter(|p| p.phase() == ProjectPhase::Prioritized)
            .map(|p| p.id())
            .collect();

        let filtered: Vec<Task> = tasks
            .iter()
            .filter(|t| project_filter.map_or(true, |pid| t.project_id() == pid))
            .cloned()
            .collect();

        let eligible_ids: Vec<String> = EligibleTaskSelector::select(&filtered)
            .into_iter()
            .map(|t| t.id().to_string())
            .collect();

        let mut selected: Vec<&'a Task> = eligible_ids
            .iter()
            .filter_map(|id| tasks.iter().find(|t| t.id() == id))
            .collect();

        selected.sort_by_key(|task| {
            let focus_rank = usize::from(!prioritized_ids.contains(task.project_id()));
            (focus_rank, task.priority(), task.id().to_string())
        });

        selected.into_iter().take(limit).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::ProjectKind;
    use crate::domain::routing::TaskComplexity;
    use crate::domain::task::{KanbanStatus, NewTaskInput, TaskPriority};

    fn mk_project(id: &str, phase: ProjectPhase) -> Project {
        Project::new(id, id, "~/Projects/x", ProjectKind::GitRepository, phase).unwrap()
    }

    fn mk_task(id: &str, project_id: &str, priority: TaskPriority, depends: Vec<&str>) -> Task {
        Task::new(NewTaskInput {
            id: id.into(),
            project_id: project_id.into(),
            external_code: None,
            title: id.into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority,
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on: depends.into_iter().map(str::to_string).collect(),
            blocked_by: None,
        })
        .unwrap()
    }

    #[test]
    fn prioritizes_focused_projects_respects_dependencies_and_caps_batch_size() {
        let projects = vec![
            mk_project("p-queue", ProjectPhase::Queue),
            mk_project("p-focus", ProjectPhase::Prioritized),
        ];
        let tasks = vec![
            mk_task("t1", "p-queue", TaskPriority::High, vec![]),
            mk_task("t2", "p-focus", TaskPriority::Medium, vec![]),
            mk_task("t3", "p-focus", TaskPriority::High, vec!["missing"]),
        ];

        assert_eq!(BatchPolicy::clamp_batch_size(0), 1);
        assert_eq!(BatchPolicy::clamp_batch_size(99), 5);

        let batch = BatchPolicy::select_batch_tasks(&projects, &tasks, None, 5);
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].id(), "t2");
        assert_eq!(batch[1].id(), "t1");

        let only_queue = BatchPolicy::select_batch_tasks(&projects, &tasks, Some("p-queue"), 1);
        assert_eq!(only_queue.len(), 1);
        assert_eq!(only_queue[0].id(), "t1");
    }

    #[test]
    fn batch_dependencies_are_scoped_to_the_tasks_project() {
        let projects = vec![
            mk_project("a", ProjectPhase::Active),
            mk_project("b", ProjectPhase::Active),
        ];
        let setup = |project_id: &str, status| {
            Task::new(NewTaskInput {
                id: format!("{project_id}-setup"),
                project_id: project_id.into(),
                external_code: Some("setup".into()),
                title: "Setup".into(),
                description: String::new(),
                status,
                priority: TaskPriority::High,
                complexity: TaskComplexity::Light,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            })
            .unwrap()
        };
        let mut tasks = vec![
            setup("a", KanbanStatus::Backlog),
            setup("b", KanbanStatus::Done),
            mk_task("by-code", "a", TaskPriority::High, vec!["setup"]),
            mk_task("by-local-id", "a", TaskPriority::High, vec!["a-setup"]),
            mk_task("by-foreign-id", "a", TaskPriority::High, vec!["b-setup"]),
            mk_task("ready", "a", TaskPriority::Low, vec![]),
        ];

        for filter in [Some("a"), None] {
            let batch = BatchPolicy::select_batch_tasks(&projects, &tasks, filter, 1);
            assert_eq!(batch[0].id(), "ready", "project filter: {filter:?}");
        }

        tasks[0] = setup("a", KanbanStatus::Done);
        for filter in [Some("a"), None] {
            let ids: Vec<_> = BatchPolicy::select_batch_tasks(&projects, &tasks, filter, 5)
                .into_iter()
                .map(Task::id)
                .collect();
            assert_eq!(ids, vec!["by-code", "by-local-id", "ready"]);
        }
    }
}
