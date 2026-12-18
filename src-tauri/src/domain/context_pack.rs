use serde::{Deserialize, Serialize};

use crate::domain::handoff::{handoff_prompt_section, StoredHandoff};
use crate::domain::memory::{MemoryDocument, MEMORY_L0_LINE_LIMIT};
use crate::domain::project::Project;
use crate::domain::task::Task;

/// Input required to assemble a deterministic fresh-context brief from Markdown memory.
pub struct ContextPackInput<'a> {
    pub project: &'a Project,
    pub task: &'a Task,
    pub memory: &'a MemoryDocument,
    pub has_agents_md: bool,
    pub allowed_mcps: &'a [String],
    pub rtk_enabled: bool,
    /// Latest saved handoff for the task, so the session resumes from it without reading the repo.
    pub handoff: Option<&'a StoredHandoff>,
}

/// Deterministic fresh-context prompt pack injected into a brand-new agent session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextPack {
    pub prompt_markdown: String,
    pub estimated_tokens: usize,
    pub l0_memory_lines: usize,
    pub warnings: Vec<String>,
}

/// Builds a concise Markdown brief so every session starts cleanly from 0 history.
pub struct ContextPackBuilder;

impl ContextPackBuilder {
    pub fn build(input: ContextPackInput<'_>) -> ContextPack {
        let mut warnings = Vec::new();
        if input.memory.exceeds_l0_limit {
            warnings.push(format!(
                "MEMORY.md has {} lines (recommended <= {MEMORY_L0_LINE_LIMIT} for lean context).",
                input.memory.total_lines
            ));
        }

        let code_badge = input
            .task
            .external_code()
            .map(|c| format!("[{c}] "))
            .unwrap_or_default();

        let verification = input
            .task
            .verification_command()
            .unwrap_or("Run the project verification gate (e.g. `sh .gate`) before finishing.");

        let mcp_line = if input.allowed_mcps.is_empty() {
            "None (0 MCP servers loaded to save context tokens)".to_string()
        } else {
            input.allowed_mcps.join(", ")
        };

        let agents_pointer = if input.has_agents_md {
            "- Read `AGENTS.md` for canonical engineering rules (TDD, DDD, Hexagonal, coverage).\n"
        } else {
            ""
        };

        let rtk_hint = if input.rtk_enabled {
            "- `rtk` CLI compression is enabled for verbose git/test commands.\n"
        } else {
            ""
        };

        let description = if input.task.description().is_empty() {
            "_No extra description provided._"
        } else {
            input.task.description()
        };

        let mut prompt_markdown = format!(
            "# Fresh-Context Task Brief — {project_name}\n\n\
             ## Task\n\
             - **ID**: `{task_id}`\n\
             - **Title**: {code_badge}{task_title}\n\
             - **Priority**: `{priority:?}` · **Complexity**: `{complexity:?}`\n\
             - **Verification**: `{verification}`\n\n\
             ### Description\n\
             {description}\n\n\
             ## Execution Hygiene\n\
             - Fresh session (0 prior chat history). Keep scope strictly focused on this task.\n\
             {agents_pointer}\
             {rtk_hint}\
             - **MCPs enabled**: {mcp_line}\n\
             - Follow TDD (failing test first), verify the gate passes, and update `MEMORY.md` with a concise milestone note.\n\n\
             ## Shared L0 Memory (`MEMORY.md`)\n\
             ```markdown\n\
             {memory_body}\n\
             ```\n",
            project_name = input.project.name(),
            task_id = input.task.id(),
            task_title = input.task.title(),
            priority = input.task.priority(),
            complexity = input.task.complexity(),
            memory_body = input.memory.content.trim(),
        );

        if let Some(handoff) = input.handoff {
            let section =
                handoff_prompt_section(&prompt_markdown, &handoff.markdown, &handoff.path);
            prompt_markdown.push_str(&section);
        }

        let estimated_tokens = prompt_markdown.chars().count().div_ceil(4);

        ContextPack {
            prompt_markdown,
            estimated_tokens,
            l0_memory_lines: input.memory.total_lines,
            warnings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{ProjectKind, ProjectPhase};
    use crate::domain::routing::TaskComplexity;
    use crate::domain::task::{KanbanStatus, NewTaskInput, TaskPriority};

    #[test]
    fn builds_lean_fresh_context_pack_and_warns_when_memory_is_oversized() {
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
            external_code: Some("k2".into()),
            title: "Build runner adapter".into(),
            description: "Implement narrow runner trait".into(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: Some("sh .gate".into()),
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();

        let short_memory = MemoryDocument::initial_template(&project);
        let pack = ContextPackBuilder::build(ContextPackInput {
            project: &project,
            task: &task,
            memory: &short_memory,
            has_agents_md: true,
            allowed_mcps: &[],
            rtk_enabled: true,
            handoff: None,
        });

        assert!(pack.warnings.is_empty());
        assert!(pack.prompt_markdown.contains("[k2] Build runner adapter"));
        assert!(pack.prompt_markdown.contains("0 MCP servers loaded"));
        assert!(pack.prompt_markdown.contains("Read `AGENTS.md`"));
        assert!(pack.prompt_markdown.contains("`rtk` CLI compression"));
        assert!(pack.estimated_tokens > 0);

        let oversized_memory = MemoryDocument::from_content("p1", "line\n".repeat(95));
        let pack_warn = ContextPackBuilder::build(ContextPackInput {
            project: &project,
            task: &task,
            memory: &oversized_memory,
            has_agents_md: false,
            allowed_mcps: &["design-canvas".into()],
            rtk_enabled: false,
            handoff: None,
        });
        assert_eq!(pack_warn.warnings.len(), 1);
        assert!(pack_warn.prompt_markdown.contains("design-canvas"));
        assert!(!pack.prompt_markdown.contains("Session Handoff"));

        let handoff = StoredHandoff {
            path: "~/.kleiber/handoffs/p1/t1-failover-9.md".into(),
            markdown: "# Session Handoff — Kleiber\nRESUME-HERE".into(),
        };
        let resumed = ContextPackBuilder::build(ContextPackInput {
            project: &project,
            task: &task,
            memory: &short_memory,
            has_agents_md: true,
            allowed_mcps: &[],
            rtk_enabled: true,
            handoff: Some(&handoff),
        });
        assert!(resumed.prompt_markdown.contains("## Session Handoff"));
        assert!(resumed.prompt_markdown.contains("RESUME-HERE"));
        assert!(resumed.prompt_markdown.contains(&handoff.path));
    }
}
