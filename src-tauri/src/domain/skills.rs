use serde::{Deserialize, Serialize};

/// Canonical portable `SKILL.md` template shared across Claude Code, Antigravity, and other agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableSkill {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub markdown_body: String,
}

/// Target agent skill directory convention inside a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTarget {
    ClaudeSkills,
    AgentSkills,
}

impl SkillTarget {
    pub fn relative_path_for(self, slug: &str) -> String {
        match self {
            Self::ClaudeSkills => format!(".claude/skills/{slug}/SKILL.md"),
            Self::AgentSkills => format!(".agent/skills/{slug}/SKILL.md"),
        }
    }

    pub fn all() -> [Self; 2] {
        [Self::ClaudeSkills, Self::AgentSkills]
    }
}

/// Pure catalog rendering Kleiber's built-in portable skills with standard YAML frontmatter.
pub struct SkillCatalog;

impl SkillCatalog {
    pub fn built_in_skills() -> Vec<PortableSkill> {
        vec![
            PortableSkill {
                slug: "kleiber-start-task".into(),
                title: "Start Task (TDD + Gate)".into(),
                description: "Start a task from fresh Markdown context using strict TDD, DDD purity, and deterministic .gate verification.".into(),
                markdown_body: "\
# Kleiber — Start Task

1. Read `AGENTS.md` and `MEMORY.md` (L0).
2. State a concise 5-line plan before editing production files.
3. Follow strict TDD (red -> green -> refactor) while keeping domain layers pure.
4. Run the project's deterministic verification gate (`sh .gate`).
5. Update `MEMORY.md` with a concise milestone bullet and propose a clean commit.".into(),
            },
            PortableSkill {
                slug: "kleiber-triage".into(),
                title: "Triage & Task Breakdown".into(),
                description: "Decompose a vague feature request into small verifiable Kanban tasks with explicit complexity tiers and checks.".into(),
                markdown_body: "\
# Kleiber — Triage

1. Split work into independent vertical slices (<= 1 session each).
2. Assign each task a complexity tier (`light`, `standard`, `deep`) and an objective verification command.
3. Call out any human decisions explicitly so blocked work never retries blindly.".into(),
            },
            PortableSkill {
                slug: "kleiber-handoff".into(),
                title: "Fresh-Context Handoff".into(),
                description: "Distill active session progress into a local handoff under ~/.kleiber/handoffs/ and refresh MEMORY.md before context grows large or switches providers.".into(),
                markdown_body: "\
# Kleiber — Handoff

1. Summarize what is completed, verified, and remaining in <= 15 lines.
2. Save the handoff outside the repository, under `~/.kleiber/handoffs/<project-id>/<task-id>-handoff-<unix-ts>.md`; Kleiber feeds the latest one for the task into the next session's brief.
3. Update `MEMORY.md` (keep <= 80 lines) so the next agent or subscription resumes from 0 chat history.".into(),
            },
            PortableSkill {
                slug: "kleiber-verify".into(),
                title: "Strict Verification Gate".into(),
                description: "Audit tests, branch coverage, DDD boundaries, and open-source leak guards before marking any task Done.".into(),
                markdown_body: "\
# Kleiber — Strict Verification

1. Run `sh .gate` and inspect every check (purity, leak guard, lint, tests, coverage, build).
2. Never claim green if any test was skipped or any coverage threshold was lowered.
3. Report exact command outputs and remaining risks concisely.".into(),
            },
        ]
    }

    pub fn render_skill_markdown(skill: &PortableSkill) -> String {
        format!(
            "---\nname: {}\ndescription: {}\n---\n\n{}\n",
            skill.slug, skill.description, skill.markdown_body
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_portable_skills_for_claude_and_agent_directories() {
        let skills = SkillCatalog::built_in_skills();
        assert_eq!(skills.len(), 4);

        let rendered = SkillCatalog::render_skill_markdown(&skills[0]);
        assert!(rendered.starts_with("---\nname: kleiber-start-task\n"));
        assert!(rendered.contains("sh .gate"));

        assert_eq!(
            SkillTarget::ClaudeSkills.relative_path_for("kleiber-verify"),
            ".claude/skills/kleiber-verify/SKILL.md"
        );
        assert_eq!(
            SkillTarget::AgentSkills.relative_path_for("kleiber-verify"),
            ".agent/skills/kleiber-verify/SKILL.md"
        );
        assert_eq!(SkillTarget::all().len(), 2);
    }
}
