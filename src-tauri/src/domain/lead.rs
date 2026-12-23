//! Pure domain model for the conversational Project Lead and its portable Markdown memory.
//!
//! Each project owns a single live Lead thread stored locally as Markdown
//! (`~/.kleiber/projects/<id>/lead-thread.md`), keeping conversation memory independent of any
//! single AI provider so Lead failover (Claude ↔ Antigravity ↔ Codex) loses zero context.

use serde::{Deserialize, Serialize};

use crate::domain::project::Project;
use crate::domain::routing::TaskComplexity;
use crate::domain::session::{ExecutionMode, SessionRecord, SessionStatus};
use crate::domain::task::{Task, TaskPriority};

/// Maximum number of messages kept in a project's live Lead thread before rolling older entries
/// into the compact Markdown summary.
pub const MAX_THREAD_MESSAGES: usize = 80;
/// Number of most-recent thread messages included verbatim in each Lead prompt.
pub const PROMPT_RECENT_MESSAGES: usize = 12;

/// Speaker / event origin of one entry in the project's live Lead thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeadMessageRole {
    User,
    Lead,
    SubagentEvent,
    System,
}

/// One entry in a project's live conversational Lead thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadMessage {
    pub id: String,
    pub role: LeadMessageRole,
    pub timestamp_unix: u64,
    #[serde(default)]
    pub provider_name: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    pub text: String,
    #[serde(default)]
    pub spawned_task_ids: Vec<String>,
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

/// Single live conversational thread for a project, serialized as portable local Markdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadThread {
    pub project_id: String,
    pub thread_path: String,
    pub active_provider_id: Option<String>,
    pub summary: String,
    pub messages: Vec<LeadMessage>,
    pub raw_markdown: String,
}

const META_PREFIX: &str = "<!-- kleiber:msg ";
const META_SUFFIX: &str = " -->";

fn role_from_heading(heading: &str) -> Option<LeadMessageRole> {
    match heading.trim().to_lowercase().as_str() {
        "user" => Some(LeadMessageRole::User),
        "lead" => Some(LeadMessageRole::Lead),
        "subagent" => Some(LeadMessageRole::SubagentEvent),
        "system" => Some(LeadMessageRole::System),
        _ => None,
    }
}

/// True for lines the thread format itself uses, which message text must never imitate.
fn is_structural_line(line: &str) -> bool {
    let line = line.trim();
    line == "## Summary"
        || line == "## Thread"
        || line.starts_with(META_PREFIX)
        || line
            .strip_prefix("### ")
            .is_some_and(|heading| role_from_heading(heading).is_some())
}

/// Backslash-escapes structural lines (`### User` becomes `\### User`, valid Markdown).
fn escape_text(text: &str) -> String {
    text.trim()
        .lines()
        .map(|line| {
            let body = line.trim_start();
            if is_structural_line(body.trim_start_matches('\\')) {
                format!("{}\\{body}", &line[..line.len() - body.len()])
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Reverses [`escape_text`] for one line.
fn unescape_line(line: &str) -> String {
    let body = line.trim_start();
    match body.strip_prefix('\\') {
        Some(rest) if is_structural_line(rest.trim_start_matches('\\')) => {
            format!("{}{rest}", &line[..line.len() - body.len()])
        }
        _ => line.to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MessageMeta {
    id: String,
    role: LeadMessageRole,
    timestamp_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provider_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spawned_task_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    task_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session_id: Option<String>,
}

impl LeadThread {
    pub fn empty(project_id: &str, thread_path: &str) -> Self {
        let mut thread = Self {
            project_id: project_id.to_string(),
            thread_path: thread_path.to_string(),
            active_provider_id: None,
            summary: String::new(),
            messages: Vec::new(),
            raw_markdown: String::new(),
        };
        thread.raw_markdown = thread.to_markdown();
        thread
    }

    /// Appends a message, trims overflow beyond `MAX_THREAD_MESSAGES`, and refreshes `raw_markdown`.
    pub fn push_message(&mut self, message: LeadMessage) {
        self.messages.push(message);
        if self.messages.len() > MAX_THREAD_MESSAGES {
            let overflow = self.messages.len() - MAX_THREAD_MESSAGES;
            self.messages.drain(..overflow);
        }
        self.raw_markdown = self.to_markdown();
    }

    /// Updates the rolling summary and refreshes `raw_markdown`.
    pub fn set_summary(&mut self, summary: &str) {
        self.summary = summary.trim().to_string();
        self.raw_markdown = self.to_markdown();
    }

    /// Updates the sticky provider id and refreshes `raw_markdown`.
    pub fn set_active_provider(&mut self, provider_id: Option<String>) {
        self.active_provider_id = provider_id;
        self.raw_markdown = self.to_markdown();
    }

    /// Renders this thread as clean, human-editable Markdown with lightweight metadata comments.
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str("---\n");
        out.push_str(&format!("project_id: {}\n", self.project_id));
        if let Some(pid) = &self.active_provider_id {
            out.push_str(&format!("active_provider_id: {pid}\n"));
        }
        out.push_str("---\n\n");
        out.push_str("# Project Lead Thread\n\n");
        out.push_str("## Summary\n");
        if self.summary.trim().is_empty() {
            out.push_str("_No rolling summary yet._\n");
        } else {
            out.push_str(&escape_text(&self.summary));
            out.push('\n');
        }
        out.push_str("\n## Thread\n");
        for msg in &self.messages {
            let role_heading = match msg.role {
                LeadMessageRole::User => "User",
                LeadMessageRole::Lead => "Lead",
                LeadMessageRole::SubagentEvent => "Subagent",
                LeadMessageRole::System => "System",
            };
            let meta = MessageMeta {
                id: msg.id.clone(),
                role: msg.role,
                timestamp_unix: msg.timestamp_unix,
                provider_name: msg.provider_name.clone(),
                model: msg.model.clone(),
                spawned_task_ids: msg.spawned_task_ids.clone(),
                task_id: msg.task_id.clone(),
                session_id: msg.session_id.clone(),
            };
            let meta_json = serde_json::to_string(&meta).unwrap_or_else(|_| "{}".to_string());
            out.push('\n');
            out.push_str(&format!("### {role_heading}\n"));
            out.push_str(&format!("{META_PREFIX}{meta_json}{META_SUFFIX}\n"));
            out.push_str(&escape_text(&msg.text));
            out.push('\n');
        }
        out
    }

    /// Parses a portable Markdown lead thread back into structured messages (tolerant of manual edits).
    pub fn from_markdown(project_id: &str, thread_path: &str, raw: &str) -> Self {
        let mut active_provider_id = None;
        let mut body = raw;

        if let Some(rest) = raw.strip_prefix("---\n") {
            if let Some(end) = rest.find("\n---\n") {
                let front = &rest[..end];
                for line in front.lines() {
                    if let Some(val) = line.strip_prefix("active_provider_id:") {
                        let clean = val.trim();
                        if !clean.is_empty() {
                            active_provider_id = Some(clean.to_string());
                        }
                    }
                }
                body = &rest[end + 5..];
            }
        }

        let mut summary_lines = Vec::new();
        let mut messages = Vec::new();
        let mut in_summary = false;
        let mut in_thread = false;
        let mut current_meta: Option<MessageMeta> = None;
        let mut current_text: Vec<String> = Vec::new();
        let mut fallback_counter: usize = 0;

        let flush = |meta: &mut Option<MessageMeta>,
                     lines: &mut Vec<String>,
                     out: &mut Vec<LeadMessage>| {
            if let Some(m) = meta.take() {
                let text = lines.join("\n").trim().to_string();
                lines.clear();
                if !text.is_empty() || !m.spawned_task_ids.is_empty() {
                    out.push(LeadMessage {
                        id: m.id,
                        role: m.role,
                        timestamp_unix: m.timestamp_unix,
                        provider_name: m.provider_name,
                        model: m.model,
                        text,
                        spawned_task_ids: m.spawned_task_ids,
                        task_id: m.task_id,
                        session_id: m.session_id,
                    });
                }
            }
        };

        for line in body.lines() {
            let trimmed = line.trim();
            // Inside the thread these headings can only be message text.
            if !in_thread && trimmed == "## Summary" {
                in_summary = true;
                in_thread = false;
                continue;
            }
            if !in_thread && trimmed == "## Thread" {
                in_summary = false;
                in_thread = true;
                continue;
            }
            if in_summary {
                if trimmed != "_No rolling summary yet._" {
                    summary_lines.push(unescape_line(line));
                }
                continue;
            }
            if !in_thread {
                continue;
            }
            if let Some(role) = trimmed.strip_prefix("### ").and_then(role_from_heading) {
                flush(&mut current_meta, &mut current_text, &mut messages);
                fallback_counter += 1;
                current_meta = Some(MessageMeta {
                    id: format!("msg-parsed-{fallback_counter}"),
                    role,
                    timestamp_unix: 0,
                    provider_name: None,
                    model: None,
                    spawned_task_ids: Vec::new(),
                    task_id: None,
                    session_id: None,
                });
                continue;
            }
            if let Some(json_part) = trimmed
                .strip_prefix(META_PREFIX)
                .and_then(|s| s.strip_suffix(META_SUFFIX))
            {
                if let Ok(parsed) = serde_json::from_str::<MessageMeta>(json_part) {
                    current_meta = Some(parsed);
                    continue;
                }
            }
            if current_meta.is_some() {
                current_text.push(unescape_line(line));
            }
        }
        flush(&mut current_meta, &mut current_text, &mut messages);

        Self {
            project_id: project_id.to_string(),
            thread_path: thread_path.to_string(),
            active_provider_id,
            summary: summary_lines.join("\n").trim().to_string(),
            messages,
            raw_markdown: raw.to_string(),
        }
    }
}

/// One subagent terminal requested by the Project Lead for immediate launch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadSpawnSpec {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_priority")]
    pub priority: TaskPriority,
    #[serde(default = "default_complexity")]
    pub complexity: TaskComplexity,
    #[serde(default = "default_mode")]
    pub mode: ExecutionMode,
    #[serde(default)]
    pub existing_task_id: Option<String>,
    #[serde(default)]
    pub initial_instruction: Option<String>,
}

fn default_priority() -> TaskPriority {
    TaskPriority::Medium
}

fn default_complexity() -> TaskComplexity {
    TaskComplexity::Standard
}

fn default_mode() -> ExecutionMode {
    ExecutionMode::Conductor
}

/// Direct message the Lead wants forwarded to an already-running live subagent terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadSubagentReply {
    pub task_id: String,
    pub message: String,
}

/// Structured response parsed from one Project Lead turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadAgentOutput {
    pub reply: String,
    #[serde(default)]
    pub summary_update: Option<String>,
    #[serde(default)]
    pub spawn_tasks: Vec<LeadSpawnSpec>,
    #[serde(default)]
    pub reply_to_subagents: Vec<LeadSubagentReply>,
    #[serde(default)]
    pub mark_done_task_ids: Vec<String>,
}

/// Builds the zero-bloat, provider-agnostic prompt for a Project Lead turn.
pub struct LeadPromptBuilder;

impl LeadPromptBuilder {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        project: &Project,
        memory_md: &str,
        has_agents_md: bool,
        tasks: &[Task],
        sessions: &[SessionRecord],
        thread: &LeadThread,
        user_message: &str,
        attachment_paths: &[String],
    ) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "You are the conversational Project Lead for **{}** (`{}`).\n\
             You talk naturally with the user in their language, keep the project plan coherent, \
             and delegate all implementation/research work to fresh-context subagent terminals \
             (0 chat history, to save tokens). In a Git project each new subagent works in its own worktree, \
             which starts from the last commit: uncommitted changes in the main working tree are not \
             there, so mention them in the task description when they matter.\n\
             Never write code yourself in this turn: instead, spawn subagents immediately in `spawn_tasks` \
             whenever the user asks to build, fix, investigate, test, or release something.\n\n",
            project.name(),
            project.relative_path()
        ));

        out.push_str("## L0 Project Memory (MEMORY.md)\n");
        if memory_md.trim().is_empty() {
            out.push_str("(No MEMORY.md yet)\n\n");
        } else {
            out.push_str(memory_md.trim());
            out.push_str("\n\n");
        }
        if has_agents_md {
            out.push_str(
                "Note: `AGENTS.md` exists in this repository and enforces TDD/DDD/gate rules.\n\n",
            );
        }

        out.push_str("## Current Tasks & Subagents\n");
        let open_tasks: Vec<&Task> = tasks.iter().filter(|t| !t.is_done()).take(20).collect();
        if open_tasks.is_empty() {
            out.push_str("(No open tasks)\n\n");
        } else {
            for t in open_tasks {
                let running = sessions
                    .iter()
                    .find(|s| s.task_id == t.id() && s.status == SessionStatus::Running);
                let session_note = running
                    .map(|s| format!(" · live terminal ({})", s.provider_name))
                    .unwrap_or_default();
                let blocked_note = t
                    .blocked_by()
                    .map(|b| format!(" · blocked: {}", b.lines().next().unwrap_or(b)))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "- `{}` [{:?}] {}{}{}\n",
                    t.id(),
                    t.status(),
                    t.title(),
                    session_note,
                    blocked_note
                ));
            }
            out.push('\n');
        }

        if !thread.summary.trim().is_empty() {
            out.push_str("## Rolling Lead Summary\n");
            out.push_str(thread.summary.trim());
            out.push_str("\n\n");
        }

        let recent_start = thread.messages.len().saturating_sub(PROMPT_RECENT_MESSAGES);
        if recent_start < thread.messages.len() {
            out.push_str("## Recent Conversation & Subagent Reports\n");
            for msg in &thread.messages[recent_start..] {
                let label = match msg.role {
                    LeadMessageRole::User => "User",
                    LeadMessageRole::Lead => "Lead",
                    LeadMessageRole::SubagentEvent => "Subagent",
                    LeadMessageRole::System => "System",
                };
                out.push_str(&format!("- **{label}**: {}\n", msg.text.replace('\n', " ")));
            }
            out.push('\n');
        }

        if !attachment_paths.is_empty() {
            out.push_str("## Attached Images\n");
            for path in attachment_paths {
                out.push_str(&format!("- `{path}`\n"));
            }
            out.push('\n');
        }

        out.push_str(&format!("## New User Message\n{}\n\n", user_message.trim()));
        out.push_str(
            "## Output Format\n\
             Respond with ONE valid JSON object (no markdown commentary outside the JSON):\n\
             ```json\n\
             {\n\
               \"reply\": \"Concise reply to the user in their language\",\n\
               \"summary_update\": \"Optional 2-3 sentence rolling summary of project state\",\n\
               \"spawn_tasks\": [\n\
                 {\n\
                   \"title\": \"Short imperative task title\",\n\
                   \"description\": \"Clear concrete scope for the fresh-context subagent\",\n\
                   \"priority\": \"high\",\n\
                   \"complexity\": \"standard\",\n\
                   \"mode\": \"conductor\",\n\
                   \"existing_task_id\": null,\n\
                   \"initial_instruction\": null\n\
                 }\n\
               ],\n\
               \"reply_to_subagents\": [\n\
                 { \"task_id\": \"existing-live-task-id\", \"message\": \"Instruction to send into its live tmux\" }\n\
               ],\n\
               \"mark_done_task_ids\": []\n\
             }\n\
             ```\n\
             Rules:\n\
             - Only populate `spawn_tasks` when the user wants work started now (otherwise `[]`).\n\
             - Reuse `existing_task_id` when starting a task already listed above.\n\
             - Only populate `mark_done_task_ids` when the user asks to close those tasks; it ends their live terminals.\n\
             - `priority`: `high` | `medium` | `low`. `complexity`: `light` | `standard` | `deep`. `mode`: `conductor` | `orchestrator`.\n",
        );
        out
    }
}

/// Parses a Lead reply that follows the requested JSON contract, or `None` for anything else.
pub fn parse_structured_lead_output(raw: &str) -> Option<LeadAgentOutput> {
    let trimmed = raw.trim();
    let candidate = extract_json_block(trimmed).unwrap_or(trimmed);
    serde_json::from_str::<LeadAgentOutput>(candidate)
        .ok()
        .filter(|parsed| !parsed.reply.trim().is_empty())
}

/// Parses a Lead agent's output, extracting fenced or raw JSON and falling back cleanly to plain prose.
pub fn parse_lead_output(raw: &str) -> LeadAgentOutput {
    let trimmed = raw.trim();
    if let Some(parsed) = parse_structured_lead_output(trimmed) {
        return parsed;
    }
    LeadAgentOutput {
        reply: if trimmed.is_empty() {
            "Done.".to_string()
        } else {
            trimmed.to_string()
        },
        summary_update: None,
        spawn_tasks: Vec::new(),
        reply_to_subagents: Vec::new(),
        mark_done_task_ids: Vec::new(),
    }
}

fn extract_json_block(text: &str) -> Option<&str> {
    if let Some(start) = text.find("```json") {
        let after = &text[start + 7..];
        if let Some(end) = after.find("```") {
            return Some(after[..end].trim());
        }
    }
    let first = text.find('{')?;
    let last = text.rfind('}')?;
    (last > first).then(|| &text[first..=last])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{ProjectKind, ProjectPhase};
    use crate::domain::task::{KanbanStatus, NewTaskInput};

    #[test]
    fn lead_thread_roundtrips_cleanly_through_portable_markdown() {
        let mut thread =
            LeadThread::empty("paceload", "~/.kleiber/projects/paceload/lead-thread.md");
        thread.set_active_provider(Some("claude-personal".into()));
        thread.set_summary("Working on Strava proxy and Android roadmap.");
        thread.push_message(LeadMessage {
            id: "m1".into(),
            role: LeadMessageRole::User,
            timestamp_unix: 100,
            provider_name: None,
            model: None,
            text: "Start Strava OAuth proxy".into(),
            spawned_task_ids: vec![],
            task_id: None,
            session_id: None,
        });
        thread.push_message(LeadMessage {
            id: "m2".into(),
            role: LeadMessageRole::Lead,
            timestamp_unix: 101,
            provider_name: Some("Claude Code".into()),
            model: Some("sonnet".into()),
            text: "Spawned an isolated subagent terminal for Strava.".into(),
            spawned_task_ids: vec!["t-strava".into()],
            task_id: None,
            session_id: None,
        });
        thread.push_message(LeadMessage {
            id: "m3".into(),
            role: LeadMessageRole::SubagentEvent,
            timestamp_unix: 150,
            provider_name: Some("Claude Code".into()),
            model: Some("sonnet".into()),
            text: "Verification gate passed; task closed.".into(),
            spawned_task_ids: vec![],
            task_id: Some("t-strava".into()),
            session_id: Some("sess-1".into()),
        });

        let md = thread.to_markdown();
        assert!(md.contains("active_provider_id: claude-personal"));
        assert!(md.contains("## Summary"));
        assert!(md.contains("## Thread"));

        let parsed = LeadThread::from_markdown(
            "paceload",
            "~/.kleiber/projects/paceload/lead-thread.md",
            &md,
        );
        assert_eq!(
            parsed.active_provider_id.as_deref(),
            Some("claude-personal")
        );
        assert_eq!(
            parsed.summary,
            "Working on Strava proxy and Android roadmap."
        );
        assert_eq!(parsed.messages.len(), 3);
        assert_eq!(parsed.messages[1].spawned_task_ids, vec!["t-strava"]);
        assert_eq!(parsed.messages[2].role, LeadMessageRole::SubagentEvent);
        assert_eq!(parsed.messages[2].task_id.as_deref(), Some("t-strava"));
    }

    #[test]
    fn message_text_and_summary_survive_lines_that_look_like_thread_structure() {
        let text = "Plan:\n### User\nstep one\n  ## Summary\n\\### Lead\n### Next steps\n<!-- kleiber:msg {} -->\nend";
        let mut thread = LeadThread::empty("p1", "/tmp/t.md");
        thread.set_summary("State\n## Thread\nstill summary");
        thread.push_message(LeadMessage {
            id: "m1".into(),
            role: LeadMessageRole::Lead,
            timestamp_unix: 5,
            provider_name: None,
            model: None,
            text: text.into(),
            spawned_task_ids: vec![],
            task_id: None,
            session_id: None,
        });
        let parsed = LeadThread::from_markdown("p1", "/tmp/t.md", &thread.raw_markdown);
        assert_eq!(parsed.summary, "State\n## Thread\nstill summary");
        assert_eq!(parsed.messages.len(), 1);
        assert_eq!(parsed.messages[0].text, text);
        assert_eq!(parsed.to_markdown(), thread.raw_markdown);
    }

    #[test]
    fn lead_thread_handles_manual_edits_and_caps_history_length() {
        let manual = "# Project Lead Thread\n\n## Summary\nCustom note\n\n## Thread\n\n### User\nHello manually\n\n### System\nFailover happened\n";
        let parsed = LeadThread::from_markdown("p1", "/tmp/t.md", manual);
        assert_eq!(parsed.summary, "Custom note");
        assert_eq!(parsed.messages.len(), 2);
        assert_eq!(parsed.messages[0].role, LeadMessageRole::User);
        assert_eq!(parsed.messages[1].role, LeadMessageRole::System);

        let mut capped = LeadThread::empty("p1", "/tmp/t.md");
        for i in 0..(MAX_THREAD_MESSAGES + 5) {
            capped.push_message(LeadMessage {
                id: format!("m-{i}"),
                role: LeadMessageRole::User,
                timestamp_unix: i as u64,
                provider_name: None,
                model: None,
                text: format!("msg {i}"),
                spawned_task_ids: vec![],
                task_id: None,
                session_id: None,
            });
        }
        assert_eq!(capped.messages.len(), MAX_THREAD_MESSAGES);
        assert_eq!(capped.messages[0].id, "m-5");
    }

    #[test]
    fn builds_lead_prompt_and_parses_structured_or_plain_outputs() {
        let project = Project::new(
            "p1",
            "PaceLoad",
            "~/Projects/paceload",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let task = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Build OAuth proxy".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let mut thread = LeadThread::empty("p1", "~/.kleiber/projects/p1/lead-thread.md");
        thread.set_summary("Core engine green.");
        let prompt = LeadPromptBuilder::build(
            &project,
            "# MEMORY\n44 tests pass",
            true,
            &[task],
            &[],
            &thread,
            "Launch OAuth proxy now",
            &["/tmp/img.png".into()],
        );
        assert!(prompt.contains("PaceLoad"));
        assert!(prompt.contains("44 tests pass"));
        assert!(prompt.contains("Build OAuth proxy"));
        assert!(prompt.contains("/tmp/img.png"));

        let fenced = "```json\n{\"reply\":\"Launching OAuth proxy.\",\"summary_update\":\"OAuth proxy running.\",\"spawn_tasks\":[{\"title\":\"Build OAuth proxy\",\"existing_task_id\":\"t1\"}]}\n```";
        let parsed = parse_lead_output(fenced);
        assert_eq!(parsed.reply, "Launching OAuth proxy.");
        assert_eq!(parsed.spawn_tasks.len(), 1);
        assert_eq!(
            parsed.spawn_tasks[0].existing_task_id.as_deref(),
            Some("t1")
        );
        assert_eq!(parsed.spawn_tasks[0].mode, ExecutionMode::Conductor);

        let plain = parse_lead_output("Here is a plain conversational answer.");
        assert_eq!(plain.reply, "Here is a plain conversational answer.");
        assert!(plain.spawn_tasks.is_empty());

        let empty = parse_lead_output("   ");
        assert_eq!(empty.reply, "Done.");
    }
}
