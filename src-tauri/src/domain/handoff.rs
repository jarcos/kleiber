/// Input data for rendering a cross-subscription Markdown handoff note.
pub struct HandoffDraft<'a> {
    pub project_name: &'a str,
    pub task_id: &'a str,
    pub task_title: &'a str,
    pub from_provider: &'a str,
    pub to_provider: &'a str,
    pub reason: &'a str,
    pub output_summary: &'a str,
}

/// Renders a concise Git-auditable Markdown handoff file (`docs/handoffs/<name>.md`)
/// so the alternate subscription can seamlessly continue from 0 chat history.
pub fn render_handoff_markdown(draft: &HandoffDraft<'_>) -> String {
    format!(
        "# Session Handoff — {project}\n\n\
         - **Task**: `{task_id}` — {task_title}\n\
         - **From**: {from_provider}\n\
         - **To**: {to_provider}\n\
         - **Reason**: {reason}\n\n\
         ## Last Recorded State\n\n\
         {summary}\n\n\
         ## Next Step\n\n\
         Inspect `git status` and `git diff`, resume the task from this point using TDD, and verify the project gate passes before finishing.\n",
        project = draft.project_name,
        task_id = draft.task_id,
        task_title = draft.task_title,
        from_provider = draft.from_provider,
        to_provider = draft.to_provider,
        reason = draft.reason,
        summary = if draft.output_summary.trim().is_empty() {
            "No output summary recorded by the previous session."
        } else {
            draft.output_summary.trim()
        },
    )
}

/// Appends a concise 1-line milestone to `MEMORY.md` without duplicating the heading.
pub fn append_milestone_to_memory(
    current_memory: &str,
    task_code: Option<&str>,
    task_title: &str,
    provider_name: &str,
    gate_passed: bool,
) -> String {
    let prefix = task_code.map(|c| format!("[`{c}`] ")).unwrap_or_default();
    let badge = if gate_passed {
        "gate green"
    } else {
        "completed (no gate)"
    };
    let bullet = format!("- {prefix}**{task_title}** — {provider_name} ({badge})");

    let placeholder = "- _(Updated automatically as tasks close in Kleiber)_";
    if current_memory.contains(placeholder) {
        return current_memory.replace(placeholder, &bullet);
    }

    if current_memory.contains("## Recent Milestones") {
        format!("{}\n{bullet}\n", current_memory.trim_end())
    } else {
        format!(
            "{}\n\n## Recent Milestones\n\n{bullet}\n",
            current_memory.trim_end()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_clean_markdown_handoff_for_provider_failover() {
        let md = render_handoff_markdown(&HandoffDraft {
            project_name: "Kleiber",
            task_id: "t42",
            task_title: "Add failover",
            from_provider: "Claude Code",
            to_provider: "Antigravity",
            reason: "Rate limit reached",
            output_summary: "Tests written, implementation half done",
        });

        assert!(md.contains("# Session Handoff — Kleiber"));
        assert!(md.contains("**From**: Claude Code"));
        assert!(md.contains("**To**: Antigravity"));
        assert!(md.contains("Tests written, implementation half done"));

        let empty_summary = render_handoff_markdown(&HandoffDraft {
            project_name: "Kleiber",
            task_id: "t42",
            task_title: "Add failover",
            from_provider: "A",
            to_provider: "B",
            reason: "Manual relay",
            output_summary: "  ",
        });
        assert!(empty_summary.contains("No output summary recorded"));
    }

    #[test]
    fn appends_concise_milestone_to_memory_md_in_all_cases() {
        let template = "# MEMORY.md\n\n## Recent Milestones\n\n- _(Updated automatically as tasks close in Kleiber)_\n";
        let first =
            append_milestone_to_memory(template, Some("k1"), "Shipped core", "Claude", true);
        assert!(first.contains("- [`k1`] **Shipped core** — Claude (gate green)"));
        assert!(!first.contains("Updated automatically"));

        let second = append_milestone_to_memory(&first, None, "Docs", "Antigravity", false);
        assert!(second.contains("- **Docs** — Antigravity (completed (no gate))"));

        let bare = "# MEMORY.md\n- Note";
        let third = append_milestone_to_memory(bare, None, "Init", "Claude", true);
        assert!(third.contains("## Recent Milestones"));
        assert!(third.contains("- **Init** — Claude (gate green)"));
    }
}
