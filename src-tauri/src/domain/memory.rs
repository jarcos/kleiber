use serde::{Deserialize, Serialize};

use crate::domain::project::Project;
use crate::domain::task::{KanbanStatus, Task};

/// Recommended L0 line cap for MEMORY.md to keep fresh-context sessions lean.
pub const MEMORY_L0_LINE_LIMIT: usize = 80;

/// Pure representation of a project's shared MEMORY.md file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryDocument {
    pub project_id: String,
    pub content: String,
    pub total_lines: usize,
    pub exceeds_l0_limit: bool,
}

impl MemoryDocument {
    pub fn from_content(project_id: impl Into<String>, content: impl Into<String>) -> Self {
        let text = content.into();
        let total_lines = text.lines().count();
        Self {
            project_id: project_id.into(),
            content: text,
            total_lines,
            exceeds_l0_limit: total_lines > MEMORY_L0_LINE_LIMIT,
        }
    }

    pub fn initial_template(project: &Project) -> Self {
        let content = format!(
            "# MEMORY.md — {name}\n\n\
             > Living L0 memory managed by Kleiber. Keep concise (<= {limit} lines)\n\
             > so every agent session starts from 0 with minimal token usage.\n\n\
             ## Current State\n\n\
             - **Phase**: `{phase:?}`\n\
             - **Kind**: `{kind:?}`\n\n\
             ## Active Decisions\n\n\
             - _(No decisions recorded yet)_\n\n\
             ## Recent Milestones\n\n\
             - _(Updated automatically as tasks close in Kleiber)_\n",
            name = project.name(),
            limit = MEMORY_L0_LINE_LIMIT,
            phase = project.phase(),
            kind = project.kind(),
        );
        Self::from_content(project.id(), content)
    }
}

/// Renders a readable Markdown snapshot (`kanban.md`) from SQLite tasks.
pub fn render_kanban_markdown(project: &Project, tasks: &[Task]) -> String {
    let columns = [
        (KanbanStatus::InProgress, "In Progress"),
        (KanbanStatus::AwaitingDecision, "Awaiting Decision"),
        (KanbanStatus::Todo, "To Do"),
        (KanbanStatus::Verification, "Verification"),
        (KanbanStatus::Backlog, "Backlog"),
        (KanbanStatus::Done, "Done"),
    ];

    let mut out = format!(
        "# Kanban — {name}\n\n\
         > Generated automatically by Kleiber from SQLite (single source of truth).\n\n",
        name = project.name()
    );

    for (status, heading) in columns {
        let items: Vec<&Task> = tasks.iter().filter(|t| t.status() == status).collect();
        out.push_str(&format!("## {heading} ({})\n\n", items.len()));

        if items.is_empty() {
            out.push_str("- _(Empty)_\n\n");
            continue;
        }

        for task in items {
            let mark = if task.is_done() { "x" } else { " " };
            let prefix = task
                .external_code()
                .map(|c| format!("[`{c}`] "))
                .unwrap_or_default();
            let blocker = task
                .blocked_by()
                .map(|b| format!(" — **Blocked:** {b}"))
                .unwrap_or_default();
            out.push_str(&format!(
                "- [{mark}] {prefix}**{title}**{blocker}\n",
                title = task.title()
            ));
        }
        out.push('\n');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{ProjectKind, ProjectPhase};
    use crate::domain::routing::TaskComplexity;
    use crate::domain::task::{NewTaskInput, TaskPriority};

    fn sample_project() -> Project {
        Project::new(
            "p1",
            "Demo Project",
            "~/Projects/demo",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap()
    }

    #[test]
    fn detects_when_l0_memory_exceeds_recommended_limit() {
        let short = MemoryDocument::initial_template(&sample_project());
        assert!(!short.exceeds_l0_limit);
        assert!(short.content.contains("Demo Project"));

        let long = MemoryDocument::from_content("p1", "line\n".repeat(90));
        assert!(long.exceeds_l0_limit);
        assert_eq!(long.total_lines, 90);
    }

    #[test]
    fn renders_kanban_markdown_with_columns_blockers_and_done_marks() {
        let project = sample_project();
        let todo = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: Some("k1".into()),
            title: "Write tests".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let blocked = Task::new(NewTaskInput {
            id: "t2".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Pick license".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on: vec![],
            blocked_by: Some("Needs human decision".into()),
        })
        .unwrap();
        let done = Task::new(NewTaskInput {
            id: "t3".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Init repo".into(),
            description: String::new(),
            status: KanbanStatus::Done,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();

        let md = render_kanban_markdown(&project, &[todo, blocked, done]);
        assert!(md.contains("# Kanban — Demo Project"));
        assert!(md.contains("- [ ] [`k1`] **Write tests**"));
        assert!(md.contains("**Blocked:** Needs human decision"));
        assert!(md.contains("- [x] **Init repo**"));
    }
}
