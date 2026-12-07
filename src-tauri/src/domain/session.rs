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
}
