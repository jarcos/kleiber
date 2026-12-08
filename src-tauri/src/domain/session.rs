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
}

/// Structured event appended to `~/.kleiber/logs/<session_id>.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLogEntry {
    pub timestamp_unix: u64,
    pub stream: String,
    pub message: String,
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
}
