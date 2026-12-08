use std::fs;

use crate::application::ports::TaskImporter;
use crate::domain::routing::TaskComplexity;
use crate::domain::task::{KanbanStatus, NewTaskInput, TaskPriority};
use crate::infrastructure::config::expand_user_path;

/// One-shot importer for Markdown Kanban boards (headings + `- [ ]` / `- [x]` checklists).
pub struct MarkdownKanbanImporter;

impl MarkdownKanbanImporter {
    pub fn parse(project_id: &str, content: &str) -> Vec<NewTaskInput> {
        let mut current_status = KanbanStatus::Todo;
        let mut current_priority = TaskPriority::Medium;
        let mut tasks = Vec::new();
        let mut index: usize = 0;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("##") {
                let heading = trimmed.trim_start_matches('#').trim().to_lowercase();
                if heading.contains("done") || heading.contains("hecho") {
                    current_status = KanbanStatus::Done;
                } else if heading.contains("backlog") || heading.contains("phase 2") {
                    current_status = KanbanStatus::Backlog;
                    current_priority = TaskPriority::Low;
                } else if heading.contains("in progress") || heading.contains("en curso") {
                    current_status = KanbanStatus::InProgress;
                } else if heading.contains("verif") || heading.contains("validat") {
                    current_status = KanbanStatus::Verification;
                } else if heading.contains("awaiting")
                    || heading.contains("blocked")
                    || heading.contains("bloquead")
                {
                    current_status = KanbanStatus::AwaitingDecision;
                } else {
                    current_status = KanbanStatus::Todo;
                    current_priority = if heading.contains("high") || heading.contains("alta") {
                        TaskPriority::High
                    } else {
                        TaskPriority::Medium
                    };
                }
                continue;
            }

            let (done, rest) = if let Some(r) = trimmed.strip_prefix("- [x] ") {
                (true, r)
            } else if let Some(r) = trimmed.strip_prefix("- [X] ") {
                (true, r)
            } else if let Some(r) = trimmed.strip_prefix("- [ ] ") {
                (false, r)
            } else {
                continue;
            };

            let (title, description) = extract_title_and_description(rest);
            if title.is_empty() {
                continue;
            }

            index += 1;
            tasks.push(NewTaskInput {
                id: format!("{project_id}-md-{index}"),
                project_id: project_id.to_string(),
                external_code: Some(format!("md-{index}")),
                title,
                description,
                status: if done {
                    KanbanStatus::Done
                } else {
                    current_status
                },
                priority: current_priority,
                complexity: TaskComplexity::Standard,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            });
        }

        tasks
    }
}

fn extract_title_and_description(text: &str) -> (String, String) {
    let clean = text.trim();
    if let Some(after_start) = clean.strip_prefix("**") {
        if let Some(end) = after_start.find("**") {
            let title = after_start[..end].trim().to_string();
            let desc = after_start[end + 2..]
                .trim()
                .trim_start_matches(':')
                .trim()
                .to_string();
            return (title, desc);
        }
    }
    (clean.to_string(), String::new())
}

impl TaskImporter for MarkdownKanbanImporter {
    fn read_from_path(
        &self,
        project_id: &str,
        file_path: &str,
    ) -> Result<Vec<NewTaskInput>, String> {
        let path = expand_user_path(file_path);
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
        Ok(Self::parse(project_id, &content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_columns_and_checkboxes_from_markdown() {
        let md = r#"
# Demo Board

## To Do — High Priority
- [ ] **Build OAuth proxy**: keep client secret off device

### Backlog
- [ ] **Cross-platform support**

## Verification
- [ ] **Smoke test on hardware**

## Done
- [x] **Initial core**: shipped to main
"#;

        let tasks = MarkdownKanbanImporter::parse("app", md);
        assert_eq!(tasks.len(), 4);
        assert_eq!(tasks[0].title, "Build OAuth proxy");
        assert_eq!(tasks[0].description, "keep client secret off device");
        assert_eq!(tasks[0].status, KanbanStatus::Todo);
        assert_eq!(tasks[0].priority, TaskPriority::High);

        assert_eq!(tasks[1].status, KanbanStatus::Backlog);
        assert_eq!(tasks[2].status, KanbanStatus::Verification);
        assert_eq!(tasks[3].status, KanbanStatus::Done);
    }

    #[test]
    fn reads_markdown_from_disk() {
        let path =
            std::env::temp_dir().join(format!("kleiber-board-en-test-{}.md", std::process::id()));
        fs::write(&path, "## To Do\n- [ ] Simple task\n").unwrap();
        let tasks = MarkdownKanbanImporter
            .read_from_path("demo", path.to_str().unwrap())
            .unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Simple task");
        let _ = fs::remove_file(&path);
    }
}
