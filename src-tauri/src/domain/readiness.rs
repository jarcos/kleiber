use serde::{Deserialize, Serialize};

use crate::domain::routing::ProviderKind;

/// Authentication and CLI availability status for a configured provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderReadinessState {
    Ready,
    SignInRequired,
    CliNotFound,
    Unsupported,
}

/// Pre-flight readiness snapshot reported to Settings and the Sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderReadiness {
    pub provider_id: String,
    pub display_name: String,
    pub state: ProviderReadinessState,
    pub detail: String,
    pub can_sign_in: bool,
}

/// Application auto-update status returned by the signed updater check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
}

impl UpdateInfo {
    pub fn up_to_date(current_version: &str) -> Self {
        Self {
            available: false,
            current_version: current_version.to_string(),
            latest_version: None,
            notes: None,
        }
    }

    pub fn available(current_version: &str, latest_version: String, notes: Option<String>) -> Self {
        Self {
            available: true,
            current_version: current_version.to_string(),
            latest_version: Some(latest_version),
            notes,
        }
    }
}

/// Returns whether Kleiber can launch an official interactive CLI sign-in flow for this kind.
pub fn supports_interactive_signin(kind: &ProviderKind) -> bool {
    matches!(
        kind,
        ProviderKind::ClaudeCli | ProviderKind::AgyCli | ProviderKind::CodexCli
    )
}

/// Pure parser for `claude auth status` JSON output.
pub fn parse_claude_auth_status(
    exit_code: i32,
    stdout: &str,
    stderr: &str,
) -> (ProviderReadinessState, String) {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(stdout.trim()) {
        if val
            .get("loggedIn")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            let method = val
                .get("authMethod")
                .and_then(|v| v.as_str())
                .unwrap_or("claude");
            let tier = val
                .get("subscriptionType")
                .or_else(|| val.get("planTier"))
                .and_then(|v| v.as_str());
            let detail = match tier {
                Some(plan) => format!("Signed in ({method} · {plan})"),
                None => format!("Signed in ({method})"),
            };
            return (ProviderReadinessState::Ready, detail);
        }
        return (
            ProviderReadinessState::SignInRequired,
            "Sign in required (run claude auth login)".to_string(),
        );
    }

    if exit_code == 0 {
        (
            ProviderReadinessState::Ready,
            "Claude CLI authenticated".to_string(),
        )
    } else {
        let msg = stderr.trim();
        let detail = if msg.is_empty() {
            "Sign in required (run claude auth login)".to_string()
        } else {
            format!("Sign in required: {msg}")
        };
        (ProviderReadinessState::SignInRequired, detail)
    }
}

/// Pure parser for `agy usage --json` readiness checks.
pub fn parse_agy_readiness(
    exit_code: i32,
    stdout: &str,
    stderr: &str,
) -> (ProviderReadinessState, String) {
    if exit_code == 0 {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(stdout.trim()) {
            let status = val.get("status").and_then(|v| v.as_str()).unwrap_or("");
            if status.eq_ignore_ascii_case("SUCCESS") {
                return (
                    ProviderReadinessState::Ready,
                    "Signed in (Antigravity CLI)".to_string(),
                );
            }
        }
        return (
            ProviderReadinessState::Ready,
            "Antigravity CLI ready".to_string(),
        );
    }
    let msg = stderr.trim();
    let detail = if msg.is_empty() {
        "Sign in required in Antigravity CLI".to_string()
    } else {
        format!("Sign in required: {msg}")
    };
    (ProviderReadinessState::SignInRequired, detail)
}

/// Maps process spawn failures (missing binary) into a clear `CliNotFound` state.
pub fn classify_missing_cli(program: &str) -> (ProviderReadinessState, String) {
    (
        ProviderReadinessState::CliNotFound,
        format!("CLI '{program}' not found in PATH"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_auth_status_json_and_fallback_states() {
        let ok_json = r#"{"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro"}"#;
        assert_eq!(
            parse_claude_auth_status(0, ok_json, ""),
            (
                ProviderReadinessState::Ready,
                "Signed in (claude.ai · pro)".to_string()
            )
        );

        let ok_no_tier = r#"{"loggedIn":true,"authMethod":"api"}"#;
        assert_eq!(
            parse_claude_auth_status(0, ok_no_tier, ""),
            (ProviderReadinessState::Ready, "Signed in (api)".to_string())
        );

        let logged_out = r#"{"loggedIn":false,"authMethod":"none"}"#;
        assert_eq!(
            parse_claude_auth_status(1, logged_out, "").0,
            ProviderReadinessState::SignInRequired
        );

        assert_eq!(
            parse_claude_auth_status(0, "ok", "").0,
            ProviderReadinessState::Ready
        );
        assert_eq!(
            parse_claude_auth_status(1, "", "").0,
            ProviderReadinessState::SignInRequired
        );
        assert!(parse_claude_auth_status(1, "", "token expired")
            .1
            .contains("token expired"));
    }

    #[test]
    fn parses_agy_readiness_and_missing_cli_helpers() {
        assert_eq!(
            parse_agy_readiness(0, r#"{"status":"SUCCESS"}"#, ""),
            (
                ProviderReadinessState::Ready,
                "Signed in (Antigravity CLI)".to_string()
            )
        );
        assert_eq!(
            parse_agy_readiness(0, "plain", "").0,
            ProviderReadinessState::Ready
        );
        assert_eq!(
            parse_agy_readiness(1, "", "").0,
            ProviderReadinessState::SignInRequired
        );
        assert!(parse_agy_readiness(1, "", "not authenticated")
            .1
            .contains("not authenticated"));

        assert_eq!(
            classify_missing_cli("claude"),
            (
                ProviderReadinessState::CliNotFound,
                "CLI 'claude' not found in PATH".to_string()
            )
        );
        assert!(supports_interactive_signin(&ProviderKind::ClaudeCli));
        assert!(supports_interactive_signin(&ProviderKind::AgyCli));
        assert!(supports_interactive_signin(&ProviderKind::CodexCli));
        assert!(!supports_interactive_signin(
            &ProviderKind::OpenAiCompatibleApi
        ));

        let current = UpdateInfo::up_to_date("0.1.1");
        assert!(!current.available);
        assert!(current.latest_version.is_none());

        let newer = UpdateInfo::available("0.1.1", "0.1.2".into(), Some("Fixes".into()));
        assert!(newer.available);
        assert_eq!(newer.latest_version.as_deref(), Some("0.1.2"));
    }
}
