use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::routing::{ModelEffort, ProviderKind};

/// How Kleiber runs an agent session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    /// Interactive terminal session persisted inside `tmux`.
    Conductor,
    /// Bounded autonomous run streaming structured JSON events.
    Orchestrator,
}

/// Lifecycle state of an agent session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Running,
    Completed,
    Failed,
    RateLimited,
}

/// Persisted metadata for an executed or running agent session.
/// Full raw/stream output lives outside SQLite in append-only `.jsonl` files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub project_id: String,
    pub task_id: String,
    pub provider_id: String,
    pub provider_name: String,
    pub provider_kind: ProviderKind,
    pub model: String,
    pub effort: ModelEffort,
    pub mode: ExecutionMode,
    pub status: SessionStatus,
    pub allowed_mcps: Vec<String>,
    pub estimated_mcp_tokens_saved: u32,
    pub rtk_enabled: bool,
    pub log_path: String,
    pub tmux_session: Option<String>,
    pub command_preview: String,
    pub started_at_unix: u64,
    pub finished_at_unix: Option<u64>,
    pub exit_code: Option<i32>,
    pub output_summary: String,
    /// Isolated Git worktree the session runs in (`None` = the project's main working tree).
    #[serde(default)]
    pub worktree_path: Option<String>,
}

/// Structured event appended to `~/.kleiber/logs/<session_id>.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLogEntry {
    pub timestamp_unix: u64,
    pub stream: String,
    pub message: String,
}

/// Pure domain decision returned when a session launch satisfies concurrency invariants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConcurrencyDecision {
    pub concurrent_project_sessions: usize,
    pub shares_working_tree: bool,
    /// True when the new session must run in its own isolated Git worktree.
    pub isolate_in_worktree: bool,
}

/// Pure domain errors for session concurrency invariants within a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConcurrencyViolation {
    /// At most one Running session is allowed per task.
    TaskAlreadyRunning {
        task_id: String,
        active_session_id: String,
    },
    /// An autonomous Orchestrator session is exclusive per project: nothing else can start while one runs.
    OrchestratorRunningInProject {
        project_id: String,
        active_session_id: String,
    },
    /// An autonomous Orchestrator session cannot start while any session is running in the project.
    ProjectBusyForOrchestrator {
        project_id: String,
        active_session_id: String,
        running_count: usize,
    },
}

impl fmt::Display for ConcurrencyViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TaskAlreadyRunning {
                task_id,
                active_session_id,
            } => write!(
                f,
                "task '{task_id}' already has an active running session ('{active_session_id}')"
            ),
            Self::OrchestratorRunningInProject {
                project_id,
                active_session_id,
            } => write!(
                f,
                "project '{project_id}' has an exclusive autonomous Orchestrator session running ('{active_session_id}'); wait for it to finish before launching another session"
            ),
            Self::ProjectBusyForOrchestrator {
                project_id,
                active_session_id,
                running_count,
            } => write!(
                f,
                "cannot start an autonomous Orchestrator session in project '{project_id}' while {running_count} session(s) are running (e.g. '{active_session_id}')"
            ),
        }
    }
}

/// Pure domain policy governing concurrent sessions inside the same project workspace.
pub struct SessionConcurrencyPolicy;

impl SessionConcurrencyPolicy {
    /// Evaluates whether a new session for `(project_id, task_id, requested_mode)` may launch
    /// given the project's existing sessions.
    ///
    /// When `worktree_isolation` is available (Git repositories), a session that would share the
    /// working tree with another live session is isolated in its own worktree instead of being
    /// rejected, so Orchestrator exclusivity only applies to shared, non-isolated workspaces.
    pub fn check_launch(
        existing_sessions: &[SessionRecord],
        project_id: &str,
        task_id: &str,
        requested_mode: ExecutionMode,
        worktree_isolation: bool,
    ) -> Result<ConcurrencyDecision, ConcurrencyViolation> {
        let running_in_project: Vec<&SessionRecord> = existing_sessions
            .iter()
            .filter(|s| s.project_id == project_id && s.status == SessionStatus::Running)
            .collect();

        if let Some(same_task) = running_in_project.iter().find(|s| s.task_id == task_id) {
            return Err(ConcurrencyViolation::TaskAlreadyRunning {
                task_id: task_id.to_string(),
                active_session_id: same_task.id.clone(),
            });
        }

        let concurrent_project_sessions = running_in_project.len();
        if worktree_isolation {
            return Ok(ConcurrencyDecision {
                concurrent_project_sessions,
                shares_working_tree: false,
                isolate_in_worktree: concurrent_project_sessions > 0,
            });
        }

        if let Some(orch) = running_in_project
            .iter()
            .find(|s| s.mode == ExecutionMode::Orchestrator)
        {
            return Err(ConcurrencyViolation::OrchestratorRunningInProject {
                project_id: project_id.to_string(),
                active_session_id: orch.id.clone(),
            });
        }

        if requested_mode == ExecutionMode::Orchestrator && !running_in_project.is_empty() {
            return Err(ConcurrencyViolation::ProjectBusyForOrchestrator {
                project_id: project_id.to_string(),
                active_session_id: running_in_project[0].id.clone(),
                running_count: running_in_project.len(),
            });
        }

        Ok(ConcurrencyDecision {
            concurrent_project_sessions,
            shares_working_tree: concurrent_project_sessions > 0,
            isolate_in_worktree: false,
        })
    }
}

/// Detects quota/rate-limit exhaustion messages across CLI providers without false positives
/// on generic code identifiers like `limit`.
pub fn detect_rate_limit(output: &str) -> bool {
    let lower = output.to_lowercase();
    let patterns = [
        "usage limit",
        "spend limit",
        "rate limit exceeded",
        "quota exceeded",
        "5-hour limit reached",
        "weekly limit reached",
        "session limit reached",
        "opus limit reached",
        "sonnet limit reached",
        "limit reached",
        "you've hit your",
        "resource_exhausted",
    ];
    patterns.iter().any(|p| lower.contains(p))
}

/// Strips ANSI CSI/OSC escape sequences and reports whether a standalone BEL (`\x07`) was present.
pub fn strip_ansi_and_osc(raw: &str) -> (String, bool) {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    let mut had_bell = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b == 0x1B {
            i += 1;
            if i >= bytes.len() {
                break;
            }
            match bytes[i] {
                b'[' => {
                    i += 1;
                    while i < bytes.len() && !(0x40..=0x7E).contains(&bytes[i]) {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1;
                    }
                }
                b']' => {
                    i += 1;
                    while i < bytes.len() {
                        if bytes[i] == 0x07 {
                            i += 1;
                            break;
                        }
                        if bytes[i] == 0x1B && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                }
                _ => {
                    i += 1;
                }
            }
        } else if b == 0x07 {
            had_bell = true;
            i += 1;
        } else {
            let ch = raw[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }

    (out, had_bell)
}

/// Detects when an interactive CLI agent (Claude Code, Antigravity, Codex) is waiting for user input.
pub fn detect_waiting_for_input(raw_chunk: &str) -> Option<&'static str> {
    let (plain, had_bell) = strip_ansi_and_osc(raw_chunk);
    let lower = plain.to_lowercase();

    let approval_patterns = [
        "do you want to proceed",
        "do you want to make this edit",
        "allow once",
        "allow for this session",
        "yes, allow",
        "yes, i trust this folder",
        "approve this",
        "allow tool",
    ];
    if approval_patterns.iter().any(|p| lower.contains(p)) {
        return Some("Permission approval required");
    }

    let question_patterns = [
        "confirm whether",
        "would you like me to",
        "enter to confirm",
        "paste code here if prompted",
        "waiting for your input",
        "please choose",
        "select an option",
    ];
    if question_patterns.iter().any(|p| lower.contains(p)) {
        return Some("Agent is asking for your confirmation");
    }

    if had_bell {
        return Some("Agent finished turn and is waiting for input");
    }

    None
}

/// Stateful pure detector that buffers rolling PTY output and debounces input-needed alerts.
#[derive(Debug, Default)]
pub struct InputPromptWatcher {
    tail: String,
    last_notified_unix: Option<u64>,
    cooldown_secs: u64,
}

impl InputPromptWatcher {
    pub fn new(cooldown_secs: u64) -> Self {
        Self {
            tail: String::new(),
            last_notified_unix: None,
            cooldown_secs,
        }
    }

    pub fn observe(&mut self, chunk: &str, now_unix: u64) -> Option<&'static str> {
        self.tail.push_str(chunk);
        if self.tail.len() > 600 {
            let mut cut = self.tail.len() - 600;
            while cut < self.tail.len() && !self.tail.is_char_boundary(cut) {
                cut += 1;
            }
            self.tail.drain(..cut);
        }
        let cooldown_ok = self.last_notified_unix.map_or(true, |last| {
            now_unix.saturating_sub(last) >= self.cooldown_secs
        });
        if !cooldown_ok {
            return None;
        }
        if let Some(reason) = detect_waiting_for_input(&self.tail) {
            self.tail.clear();
            self.last_notified_unix = Some(now_unix);
            Some(reason)
        } else {
            None
        }
    }
}

/// Validates an external HTTP/HTTPS URL before opening it in the OS browser.
pub fn validate_external_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let allowed = trimmed.starts_with("https://") || trimmed.starts_with("http://");
    if !allowed || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("only valid http:// or https:// URLs can be opened".to_string());
    }
    Ok(trimmed.to_string())
}

/// 1 MiB ceiling on plain-text clipboard writes originating from an embedded terminal.
pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 1_048_576;

/// Validates a terminal clipboard write payload before handing it to the OS clipboard port.
pub fn validate_clipboard_write(text: &str) -> Result<&str, String> {
    if text.is_empty() {
        return Err("clipboard write payload cannot be empty".to_string());
    }
    if text.len() > MAX_CLIPBOARD_TEXT_BYTES {
        return Err(format!(
            "clipboard payload ({} bytes) exceeds maximum ({MAX_CLIPBOARD_TEXT_BYTES} bytes)",
            text.len()
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_provider_rate_limits_without_false_positives() {
        assert!(detect_rate_limit(
            "Error: You've hit your monthly spend limit. Resets tomorrow."
        ));
        assert!(detect_rate_limit("5-hour limit reached, please wait"));
        assert!(detect_rate_limit(
            "HTTP 429 RESOURCE_EXHAUSTED quota exceeded"
        ));
        assert!(!detect_rate_limit(
            "fn paginate(limit: usize) -> Vec<Item> { ... }"
        ));
    }

    #[test]
    fn strips_ansi_and_detects_agent_waiting_for_input_without_false_positives() {
        let (clean_osc, bell_osc) =
            strip_ansi_and_osc("\x1b]0;Kleiber\x07\x1b[32mRunning tests\x1b[0m");
        assert_eq!(clean_osc, "Running tests");
        assert!(!bell_osc);
        assert_eq!(
            detect_waiting_for_input("\x1b]0;Title\x07Compiling crate"),
            None
        );

        assert_eq!(
            detect_waiting_for_input("\x1b[33mDo you want to proceed?\x1b[0m (1. Yes, allow once)"),
            Some("Permission approval required")
        );
        assert_eq!(
            detect_waiting_for_input("Next, let's confirm whether you'd like me to push."),
            Some("Agent is asking for your confirmation")
        );
        assert_eq!(
            detect_waiting_for_input("Done.\x07"),
            Some("Agent finished turn and is waiting for input")
        );
        assert_eq!(detect_waiting_for_input("test result: ok. 81 passed"), None);

        let mut watcher = InputPromptWatcher::new(20);
        assert_eq!(watcher.observe("Do you want ", 100), None);
        assert_eq!(
            watcher.observe("to proceed?", 101),
            Some("Permission approval required")
        );
        // Cooldown suppresses duplicate alerts within 20s
        assert_eq!(watcher.observe("Allow once?", 110), None);
        // After cooldown elapses, new prompt triggers cleanly
        assert_eq!(
            watcher.observe(&format!("{}Allow once?", "x".repeat(700)), 125),
            Some("Permission approval required")
        );

        assert_eq!(
            validate_external_url(" https://github.com/jarcos/kleiber ").unwrap(),
            "https://github.com/jarcos/kleiber"
        );
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("https://example.com/a b").is_err());
    }

    #[test]
    fn bounds_clipboard_writes_to_non_empty_payloads_up_to_one_mebibyte() {
        assert_eq!(
            validate_clipboard_write("Línea 1: café 🚀\nLínea 2").unwrap(),
            "Línea 1: café 🚀\nLínea 2"
        );
        assert!(validate_clipboard_write("").is_err());
        let exact = "x".repeat(MAX_CLIPBOARD_TEXT_BYTES);
        assert_eq!(
            validate_clipboard_write(&exact).unwrap().len(),
            MAX_CLIPBOARD_TEXT_BYTES
        );
        let oversized = "x".repeat(MAX_CLIPBOARD_TEXT_BYTES + 1);
        assert!(validate_clipboard_write(&oversized).is_err());
    }

    fn make_session(
        id: &str,
        project_id: &str,
        task_id: &str,
        mode: ExecutionMode,
        status: SessionStatus,
    ) -> SessionRecord {
        SessionRecord {
            id: id.into(),
            project_id: project_id.into(),
            task_id: task_id.into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: ModelEffort::Medium,
            mode,
            status,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            log_path: format!("{id}.jsonl"),
            tmux_session: (mode == ExecutionMode::Conductor).then(|| format!("kleiber-{id}")),
            command_preview: "claude".into(),
            started_at_unix: 100,
            finished_at_unix: (status != SessionStatus::Running).then_some(200),
            exit_code: (status != SessionStatus::Running).then_some(0),
            output_summary: String::new(),
            worktree_path: None,
        }
    }

    #[test]
    fn allows_concurrent_conductor_sessions_on_different_tasks_of_same_project() {
        let existing = vec![make_session(
            "s1",
            "p1",
            "t1",
            ExecutionMode::Conductor,
            SessionStatus::Running,
        )];

        // First session in an empty project does not share the working tree.
        let first = SessionConcurrencyPolicy::check_launch(
            &[],
            "p1",
            "t1",
            ExecutionMode::Conductor,
            false,
        )
        .unwrap();
        assert_eq!(first.concurrent_project_sessions, 0);
        assert!(!first.shares_working_tree);

        // Second Conductor session on a different task in the same project is allowed
        // and reports that it shares the working tree.
        let second = SessionConcurrencyPolicy::check_launch(
            &existing,
            "p1",
            "t2",
            ExecutionMode::Conductor,
            false,
        )
        .unwrap();
        assert_eq!(second.concurrent_project_sessions, 1);
        assert!(second.shares_working_tree);
    }

    #[test]
    fn rejects_second_running_session_for_same_task() {
        let existing = vec![make_session(
            "s1",
            "p1",
            "t1",
            ExecutionMode::Conductor,
            SessionStatus::Running,
        )];

        let err = SessionConcurrencyPolicy::check_launch(
            &existing,
            "p1",
            "t1",
            ExecutionMode::Conductor,
            false,
        )
        .unwrap_err();
        assert_eq!(
            err,
            ConcurrencyViolation::TaskAlreadyRunning {
                task_id: "t1".into(),
                active_session_id: "s1".into(),
            }
        );
        assert!(err.to_string().contains("t1"));
        assert!(err.to_string().contains("s1"));
    }

    #[test]
    fn enforces_orchestrator_exclusivity_in_both_directions() {
        // Direction 1: Conductor running -> Orchestrator rejected on any task in project.
        let with_conductor = vec![make_session(
            "s-cond",
            "p1",
            "t1",
            ExecutionMode::Conductor,
            SessionStatus::Running,
        )];
        let err_orch = SessionConcurrencyPolicy::check_launch(
            &with_conductor,
            "p1",
            "t2",
            ExecutionMode::Orchestrator,
            false,
        )
        .unwrap_err();
        assert_eq!(
            err_orch,
            ConcurrencyViolation::ProjectBusyForOrchestrator {
                project_id: "p1".into(),
                active_session_id: "s-cond".into(),
                running_count: 1,
            }
        );
        assert!(err_orch.to_string().contains("Orchestrator"));
        assert!(err_orch.to_string().contains("s-cond"));

        // Direction 2: Orchestrator running -> neither Conductor nor Orchestrator can start.
        let with_orchestrator = vec![make_session(
            "s-orch",
            "p1",
            "t1",
            ExecutionMode::Orchestrator,
            SessionStatus::Running,
        )];
        let err_cond = SessionConcurrencyPolicy::check_launch(
            &with_orchestrator,
            "p1",
            "t2",
            ExecutionMode::Conductor,
            false,
        )
        .unwrap_err();
        assert_eq!(
            err_cond,
            ConcurrencyViolation::OrchestratorRunningInProject {
                project_id: "p1".into(),
                active_session_id: "s-orch".into(),
            }
        );
        assert!(err_cond.to_string().contains("Orchestrator"));
        assert!(err_cond.to_string().contains("s-orch"));

        let err_orch2 = SessionConcurrencyPolicy::check_launch(
            &with_orchestrator,
            "p1",
            "t2",
            ExecutionMode::Orchestrator,
            false,
        )
        .unwrap_err();
        assert_eq!(
            err_orch2,
            ConcurrencyViolation::OrchestratorRunningInProject {
                project_id: "p1".into(),
                active_session_id: "s-orch".into(),
            }
        );

        // Orchestrator on an idle project is allowed.
        let idle = SessionConcurrencyPolicy::check_launch(
            &[],
            "p1",
            "t1",
            ExecutionMode::Orchestrator,
            false,
        )
        .unwrap();
        assert_eq!(idle.concurrent_project_sessions, 0);
        assert!(!idle.shares_working_tree);
    }

    #[test]
    fn isolates_concurrent_sessions_in_git_worktrees_instead_of_rejecting_them() {
        let with_conductor = vec![make_session(
            "s-cond",
            "p1",
            "t1",
            ExecutionMode::Conductor,
            SessionStatus::Running,
        )];

        // A lone session keeps the main working tree (no worktree overhead).
        let solo =
            SessionConcurrencyPolicy::check_launch(&[], "p1", "t1", ExecutionMode::Conductor, true)
                .unwrap();
        assert!(!solo.isolate_in_worktree);
        assert!(!solo.shares_working_tree);

        // Orchestrator next to a live Conductor session gets its own worktree.
        let orch = SessionConcurrencyPolicy::check_launch(
            &with_conductor,
            "p1",
            "t2",
            ExecutionMode::Orchestrator,
            true,
        )
        .unwrap();
        assert!(orch.isolate_in_worktree);
        assert!(!orch.shares_working_tree);
        assert_eq!(orch.concurrent_project_sessions, 1);

        // Conductor next to a live Orchestrator session is isolated too.
        let with_orchestrator = vec![make_session(
            "s-orch",
            "p1",
            "t1",
            ExecutionMode::Orchestrator,
            SessionStatus::Running,
        )];
        let cond = SessionConcurrencyPolicy::check_launch(
            &with_orchestrator,
            "p1",
            "t2",
            ExecutionMode::Conductor,
            true,
        )
        .unwrap();
        assert!(cond.isolate_in_worktree);

        // The same task can still never run twice.
        let dup = SessionConcurrencyPolicy::check_launch(
            &with_orchestrator,
            "p1",
            "t1",
            ExecutionMode::Conductor,
            true,
        )
        .unwrap_err();
        assert!(matches!(
            dup,
            ConcurrencyViolation::TaskAlreadyRunning { .. }
        ));
    }

    #[test]
    fn ignores_non_running_sessions_and_other_projects() {
        let existing = vec![
            make_session(
                "s-done",
                "p1",
                "t1",
                ExecutionMode::Orchestrator,
                SessionStatus::Completed,
            ),
            make_session(
                "s-fail",
                "p1",
                "t1",
                ExecutionMode::Conductor,
                SessionStatus::Failed,
            ),
            make_session(
                "s-rl",
                "p1",
                "t1",
                ExecutionMode::Conductor,
                SessionStatus::RateLimited,
            ),
            make_session(
                "s-other-proj",
                "p2",
                "t9",
                ExecutionMode::Orchestrator,
                SessionStatus::Running,
            ),
        ];

        assert!(SessionConcurrencyPolicy::check_launch(
            &existing,
            "p1",
            "t1",
            ExecutionMode::Conductor,
            false
        )
        .is_ok());
        assert!(SessionConcurrencyPolicy::check_launch(
            &existing,
            "p1",
            "t1",
            ExecutionMode::Orchestrator,
            false
        )
        .is_ok());
    }
}
