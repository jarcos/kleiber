use serde::{Deserialize, Serialize};

use crate::domain::project::Project;
use crate::domain::routing::TaskComplexity;
use crate::domain::task::{KanbanStatus, Task, TaskPriority};

/// Single conversational turn inside an ephemeral task-scoping (triage) session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriageTurn {
    pub role: String,
    pub content: String,
}

/// Structured task proposal returned by a scoping agent before/after persisting on the board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriageTaskDraft {
    pub title: String,
    pub description: String,
    pub priority: TaskPriority,
    pub complexity: TaskComplexity,
    pub verification_command: Option<String>,
    pub blocked_by: Option<String>,
    pub started_execution: bool,
    pub assistant_reply: String,
    pub follow_up_questions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawDraftJson {
    title: Option<String>,
    description: Option<String>,
    priority: Option<String>,
    complexity: Option<String>,
    verification_command: Option<String>,
    blocked_by: Option<String>,
    started_execution: Option<bool>,
    assistant_reply: Option<String>,
    follow_up_questions: Option<Vec<String>>,
}

/// Pure domain service assembling task-scoping prompts and parsing structured agent responses.
pub struct TriagePromptBuilder;

impl TriagePromptBuilder {
    pub fn build_scoping_prompt(
        project: &Project,
        memory_md: &str,
        has_agents_md: bool,
        history: &[TriageTurn],
        existing_task: Option<&Task>,
        image_paths: &[String],
    ) -> String {
        let mut out = format!(
            "You are Kleiber's Task Scoping Agent for project \"{name}\" ({path}, kind: {kind:?}).\n\
             Your session purpose is TASK CREATION & REFINEMENT ONLY.\n\
             - Do NOT edit files, run destructive commands, or implement the task unless the user explicitly asks to begin implementation right now.\n\
             - Keep the task concrete, verifiable, and aligned with the project's architecture.\n\n",
            name = project.name(),
            path = project.relative_path(),
            kind = project.kind(),
        );

        if has_agents_md {
            out.push_str("Note: This repository has an `AGENTS.md` engineering contract.\n");
        }

        let trimmed_mem = memory_md.trim();
        if !trimmed_mem.is_empty() {
            out.push_str("\n## Project MEMORY.md (L0)\n\n");
            out.push_str(trimmed_mem);
            out.push('\n');
        }

        if let Some(task) = existing_task {
            out.push_str(&format!(
                "\n## Existing Task Being Refined\n- ID: `{}`\n- Current title: {}\n- Current status: `{:?}`\n- Current description:\n{}\n",
                task.id(),
                task.title(),
                task.status(),
                task.description()
            ));
        }

        if !image_paths.is_empty() {
            out.push_str(
                "\n## Attached Images\nThe operator attached these images to the request. \
                 Look at them if you can read images, and use them to scope the task:\n",
            );
            for path in image_paths {
                out.push_str(&format!("- {path}\n"));
            }
        }

        out.push_str("\n## Scoping Conversation\n");
        for turn in history {
            out.push_str(&format!(
                "- {}: {}\n",
                turn.role.to_uppercase(),
                turn.content
            ));
        }

        out.push_str(
            "\nRespond ONLY with a single JSON object wrapped in ```json ... ``` with these fields:\n\
             {\n\
               \"title\": \"concise actionable task title\",\n\
               \"description\": \"clear scope, deliverables, and acceptance criteria\",\n\
               \"priority\": \"high\" | \"medium\" | \"low\",\n\
               \"complexity\": \"light\" | \"standard\" | \"deep\",\n\
               \"verification_command\": \"optional shell check or null\",\n\
               \"blocked_by\": \"null unless a human credential/decision blocks starting\",\n\
               \"started_execution\": false,\n\
               \"assistant_reply\": \"brief summary of the created/updated task and invitation to add details or close this scoping session\",\n\
               \"follow_up_questions\": [\"optional clarifying question 1\"]\n\
             }\n",
        );

        out
    }

    pub fn parse_agent_draft(raw_output: &str, fallback_user_prompt: &str) -> TriageTaskDraft {
        if let Some(json_str) = Self::extract_json_block(raw_output) {
            if let Ok(raw) = serde_json::from_str::<RawDraftJson>(&json_str) {
                let title = raw
                    .title
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| Self::fallback_title(fallback_user_prompt));
                let description = raw
                    .description
                    .map(|d| d.trim().to_string())
                    .filter(|d| !d.is_empty())
                    .unwrap_or_else(|| fallback_user_prompt.trim().to_string());
                let priority = Self::parse_priority(raw.priority.as_deref());
                let complexity = Self::parse_complexity(raw.complexity.as_deref());
                let verification_command = raw
                    .verification_command
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty());
                let blocked_by = raw
                    .blocked_by
                    .map(|b| b.trim().to_string())
                    .filter(|b| !b.is_empty());
                let started_execution = raw.started_execution.unwrap_or(false);
                let assistant_reply = raw
                    .assistant_reply
                    .map(|r| r.trim().to_string())
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| {
                        "Task scoped on the board. Add more details to refine it, or close this scoping session.".to_string()
                    });
                let follow_up_questions = raw
                    .follow_up_questions
                    .unwrap_or_default()
                    .into_iter()
                    .map(|q| q.trim().to_string())
                    .filter(|q| !q.is_empty())
                    .collect();

                return TriageTaskDraft {
                    title,
                    description,
                    priority,
                    complexity,
                    verification_command,
                    blocked_by,
                    started_execution,
                    assistant_reply,
                    follow_up_questions,
                };
            }
        }

        // Graceful fallback when an agent replies in plain prose instead of JSON.
        let cleaned_prose = raw_output.trim();
        let description = if cleaned_prose.is_empty() {
            fallback_user_prompt.trim().to_string()
        } else {
            format!(
                "{}\n\n---\nAgent notes:\n{}",
                fallback_user_prompt.trim(),
                cleaned_prose.chars().take(1200).collect::<String>()
            )
        };
        let complexity = Self::infer_complexity(fallback_user_prompt);
        TriageTaskDraft {
            title: Self::fallback_title(fallback_user_prompt),
            description,
            priority: TaskPriority::Medium,
            complexity,
            verification_command: None,
            blocked_by: None,
            started_execution: false,
            assistant_reply: "Task created on the board from your prompt. Add more details below to refine it, or close this scoping session.".to_string(),
            follow_up_questions: vec![],
        }
    }

    /// Maps a parsed triage draft to the exact Kanban column reflecting session semantics.
    pub fn target_status(draft: &TriageTaskDraft) -> KanbanStatus {
        if draft.started_execution {
            KanbanStatus::InProgress
        } else if draft.blocked_by.is_some() {
            KanbanStatus::AwaitingDecision
        } else {
            KanbanStatus::Todo
        }
    }

    fn extract_json_block(raw: &str) -> Option<String> {
        if let Some(start) = raw.find("```json") {
            let after = &raw[start + 7..];
            if let Some(end) = after.find("```") {
                return Some(after[..end].trim().to_string());
            }
        }
        let open = raw.find('{')?;
        let close = raw.rfind('}')?;
        if close > open {
            return Some(raw[open..=close].trim().to_string());
        }
        None
    }

    fn parse_priority(raw: Option<&str>) -> TaskPriority {
        match raw.unwrap_or("").trim().to_lowercase().as_str() {
            "high" | "p1" | "alta" => TaskPriority::High,
            "low" | "p3" | "baja" => TaskPriority::Low,
            _ => TaskPriority::Medium,
        }
    }

    fn parse_complexity(raw: Option<&str>) -> TaskComplexity {
        match raw.unwrap_or("").trim().to_lowercase().as_str() {
            "light" | "low" | "small" => TaskComplexity::Light,
            "deep" | "high" | "large" => TaskComplexity::Deep,
            _ => TaskComplexity::Standard,
        }
    }

    fn infer_complexity(prompt: &str) -> TaskComplexity {
        let lower = prompt.to_lowercase();
        if lower.contains("sign")
            || lower.contains("firmada")
            || lower.contains("notariz")
            || lower.contains("architect")
            || lower.contains("migra")
            || lower.contains("dmg")
        {
            TaskComplexity::Deep
        } else {
            TaskComplexity::Standard
        }
    }

    fn fallback_title(prompt: &str) -> String {
        let first_line = prompt
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("Scoped task");
        let clean = first_line.trim_end_matches('.');
        if clean.chars().count() > 80 {
            let prefix: String = clean.chars().take(77).collect();
            format!("{prefix}...")
        } else {
            clean.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{ProjectKind, ProjectPhase};
    use crate::domain::task::NewTaskInput;

    fn sample_project() -> Project {
        Project::new(
            "kleiber",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap()
    }

    #[test]
    fn builds_scoping_prompt_with_memory_history_and_existing_task() {
        let project = sample_project();
        let existing = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "kleiber".into(),
            external_code: None,
            title: "Build signed DMG release".into(),
            description: "Initial scope".into(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Deep,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();

        let prompt = TriagePromptBuilder::build_scoping_prompt(
            &project,
            "# MEMORY.md\n- Tauri v2 desktop app",
            true,
            &[TriageTurn {
                role: "user".into(),
                content: "Sign with Apple Developer ID and publish to GitHub Releases".into(),
            }],
            Some(&existing),
            &[],
        );
        assert!(!prompt.contains("Attached Images"));
        let with_images = TriagePromptBuilder::build_scoping_prompt(
            &project,
            "",
            false,
            &[],
            None,
            &["/drop/bug.png".to_string()],
        );
        assert!(with_images.contains("## Attached Images"));
        assert!(with_images.contains("- /drop/bug.png"));
        assert!(prompt.contains("TASK CREATION & REFINEMENT ONLY"));
        assert!(prompt.contains("AGENTS.md"));
        assert!(prompt.contains("Tauri v2 desktop app"));
        assert!(prompt.contains("Build signed DMG release"));
        assert!(prompt.contains("Apple Developer ID"));
    }

    #[test]
    fn parses_fenced_json_and_maps_status_semantics_and_fallback() {
        let fenced = r#"
Here is the scoped task:
```json
{
  "title": "Signed macOS DMG release & GitHub Releases workflow",
  "description": "Configure Tauri DMG bundling, Apple Developer code signing, notarization, and GitHub Release uploads.",
  "priority": "high",
  "complexity": "deep",
  "verification_command": "sh .gate && pnpm tauri build --bundles dmg",
  "blocked_by": null,
  "started_execution": false,
  "assistant_reply": "Created the release task in To Do. Let me know your Apple Team ID if you want it added to the spec.",
  "follow_up_questions": ["Do you want automatic notarization in GitHub Actions?"]
}
```
"#;
        let draft = TriagePromptBuilder::parse_agent_draft(fenced, "Release dmg");
        assert_eq!(
            draft.title,
            "Signed macOS DMG release & GitHub Releases workflow"
        );
        assert_eq!(draft.priority, TaskPriority::High);
        assert_eq!(draft.complexity, TaskComplexity::Deep);
        assert_eq!(
            TriagePromptBuilder::target_status(&draft),
            KanbanStatus::Todo
        );
        assert_eq!(draft.follow_up_questions.len(), 1);

        let started_json = r#"{"title":"Quick fix","description":"Started now","priority":"low","complexity":"light","started_execution":true}"#;
        let started = TriagePromptBuilder::parse_agent_draft(started_json, "Fix");
        assert_eq!(
            TriagePromptBuilder::target_status(&started),
            KanbanStatus::InProgress
        );
        assert_eq!(started.priority, TaskPriority::Low);
        assert_eq!(started.complexity, TaskComplexity::Light);

        let blocked_json =
            r#"{"title":"Needs creds","description":"Wait","blocked_by":"Missing Team ID"}"#;
        let blocked = TriagePromptBuilder::parse_agent_draft(blocked_json, "Creds");
        assert_eq!(
            TriagePromptBuilder::target_status(&blocked),
            KanbanStatus::AwaitingDecision
        );

        let prose = TriagePromptBuilder::parse_agent_draft(
            "Plain notes from CLI",
            "Prepara una release firmada en dmg para descargar desde GitHub con mi cuenta developer.",
        );
        assert_eq!(prose.complexity, TaskComplexity::Deep);
        assert!(prose.description.contains("Plain notes from CLI"));
    }
}
