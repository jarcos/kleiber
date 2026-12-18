use serde::{Deserialize, Serialize};

use crate::domain::project::Project;
use crate::domain::task::{KanbanStatus, Task};

/// Recommended L0 line cap for MEMORY.md to keep fresh-context sessions lean.
pub const MEMORY_L0_LINE_LIMIT: usize = 80;

/// Lightweight factual snapshot gathered from a workspace directory for MEMORY.md bootstrapping.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub summary: Option<String>,
    pub git_branch: Option<String>,
    pub git_remote: Option<String>,
    pub gate_command: Option<String>,
    pub recent_commits: Vec<String>,
    pub pointers: Vec<String>,
    #[serde(default)]
    pub detected_stack: Vec<String>,
    #[serde(default)]
    pub manifests: Vec<String>,
    #[serde(default)]
    pub has_readme: bool,
}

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

    /// Generates a rich, concise L0 MEMORY.md from real workspace metadata and Kanban tasks.
    pub fn bootstrap_template(
        project: &Project,
        tasks: &[Task],
        snapshot: &WorkspaceSnapshot,
    ) -> Self {
        let mut lines = vec![
            format!("# MEMORY.md — {}", project.name()),
            String::new(),
            format!(
                "> Living L0 memory managed by Kleiber (keep <= {MEMORY_L0_LINE_LIMIT} lines so every agent starts from 0 with clean context)."
            ),
            String::new(),
            "## Current State".to_string(),
            String::new(),
            format!("- **Phase**: `{:?}` · **Kind**: `{:?}`", project.phase(), project.kind()),
        ];

        if let Some(summary) = snapshot
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            lines.push(format!("- **Summary**: {summary}"));
        }
        if let Some(branch) = snapshot
            .git_branch
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let remote_part = snapshot
                .git_remote
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|r| format!(" · **Remote**: `{r}`"))
                .unwrap_or_default();
            lines.push(format!("- **Git branch**: `{branch}`{remote_part}"));
        }
        if !snapshot.detected_stack.is_empty() {
            lines.push(format!(
                "- **Stack**: {}",
                snapshot.detected_stack.join(" · ")
            ));
        }
        if let Some(gate) = snapshot
            .gate_command
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            lines.push(format!("- **Verification gate**: `{gate}`"));
        }

        let done_count = tasks.iter().filter(|t| t.is_done()).count();
        let open_tasks: Vec<&Task> = tasks.iter().filter(|t| !t.is_done()).collect();
        if !tasks.is_empty() {
            lines.push(format!(
                "- **Kanban progress**: {done_count} done · {} open",
                open_tasks.len()
            ));
        }

        lines.push(String::new());
        lines.push("## Active Focus & Decisions".to_string());
        lines.push(String::new());

        let blockers: Vec<&Task> = open_tasks
            .iter()
            .copied()
            .filter(|t| t.status() == KanbanStatus::AwaitingDecision)
            .take(4)
            .collect();
        let active: Vec<&Task> = open_tasks
            .iter()
            .copied()
            .filter(|t| t.status() != KanbanStatus::AwaitingDecision)
            .take(5)
            .collect();

        for task in &blockers {
            let code = task
                .external_code()
                .map(|c| format!("`{c}` "))
                .unwrap_or_default();
            let reason = task.blocked_by().unwrap_or("Human decision required");
            lines.push(format!("- **[Blocked]** {code}{} — {reason}", task.title()));
        }
        for task in &active {
            let code = task
                .external_code()
                .map(|c| format!("`{c}` "))
                .unwrap_or_default();
            lines.push(format!(
                "- **[{:?}]** {code}{}",
                task.status(),
                task.title()
            ));
        }
        if blockers.is_empty() && active.is_empty() {
            lines
                .push("- No open Kanban tasks yet — add or import tasks from Kleiber.".to_string());
        }

        lines.push(String::new());
        lines.push("## Recent Milestones".to_string());
        lines.push(String::new());

        if !snapshot.recent_commits.is_empty() {
            for commit in snapshot.recent_commits.iter().take(5) {
                lines.push(format!("- `{commit}`"));
            }
        } else if done_count > 0 {
            for task in tasks.iter().filter(|t| t.is_done()).rev().take(5) {
                let code = task
                    .external_code()
                    .map(|c| format!("`{c}` "))
                    .unwrap_or_default();
                lines.push(format!("- [x] {code}{}", task.title()));
            }
        } else {
            lines.push(
                "- Workspace indexed in Kleiber; milestones append automatically as tasks close."
                    .to_string(),
            );
        }

        if !snapshot.pointers.is_empty() {
            lines.push(String::new());
            lines.push("## Pointers".to_string());
            lines.push(String::new());
            let joined = snapshot
                .pointers
                .iter()
                .take(8)
                .map(|p| format!("`{p}`"))
                .collect::<Vec<_>>()
                .join(" · ");
            lines.push(format!("- {joined}"));
        }

        let content = lines.into_iter().take(75).collect::<Vec<_>>().join("\n") + "\n";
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
            if !task.attachments().is_empty() {
                let names: Vec<&str> = task
                    .attachments()
                    .iter()
                    .map(|a| a.file_name.as_str())
                    .collect();
                out.push_str(&format!("  - Images: {}\n", names.join(", ")));
            }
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
        assert!(!md.contains("Images:"));
    }

    #[test]
    fn kanban_markdown_lists_attachment_file_names_only() {
        let project = sample_project();
        let mut task = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Fix layout".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        task.attach(vec![crate::domain::attachment::TaskAttachment {
            file_name: "bug.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 3,
            stored_path: "t1/01-bug.png".into(),
        }]);
        let md = render_kanban_markdown(&project, &[task]);
        assert!(md.contains("  - Images: bug.png"));
        assert!(!md.contains("t1/01-bug.png"));
    }

    #[test]
    fn bootstraps_rich_l0_memory_from_workspace_snapshot_and_tasks() {
        let project = sample_project();
        let blocked = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: Some("k1".into()),
            title: "Choose storage".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Deep,
            verification_command: None,
            depends_on: vec![],
            blocked_by: Some("SQLite vs Postgres".into()),
        })
        .unwrap();
        let todo = Task::new(NewTaskInput {
            id: "t2".into(),
            project_id: "p1".into(),
            external_code: Some("k2".into()),
            title: "Add tests".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();

        let snap = WorkspaceSnapshot {
            summary: Some("Local-first AI orchestrator.".into()),
            git_branch: Some("main".into()),
            git_remote: Some("git@github.com:org/demo.git".into()),
            gate_command: Some("sh .gate".into()),
            recent_commits: vec!["abc1234 2026-12-07 feat: init".into()],
            pointers: vec!["AGENTS.md".into(), "README.md".into()],
            detected_stack: vec!["Rust".into(), "TypeScript".into()],
            manifests: vec!["Cargo.toml".into(), "package.json".into()],
            has_readme: true,
        };

        let doc = MemoryDocument::bootstrap_template(&project, &[blocked, todo], &snap);
        assert!(!doc.exceeds_l0_limit);
        assert!(doc.content.contains("Local-first AI orchestrator."));
        assert!(doc.content.contains("Rust · TypeScript"));
        assert!(doc.content.contains("`main`"));
        assert!(doc.content.contains("`sh .gate`"));
        assert!(doc.content.contains("[Blocked]"));
        assert!(doc.content.contains("abc1234"));
        assert!(doc.content.contains("`AGENTS.md`"));

        let empty_doc =
            MemoryDocument::bootstrap_template(&project, &[], &WorkspaceSnapshot::default());
        assert!(empty_doc.content.contains("No open Kanban tasks yet"));
        assert!(empty_doc.content.contains("Workspace indexed in Kleiber"));
    }
}
