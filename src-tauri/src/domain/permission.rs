//! Provider-neutral permission mode of interactive agent terminals.

use serde::{Deserialize, Serialize};

/// How much an interactive agent may do before asking the operator.
/// Each runner adapter translates it into its own CLI flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalPermissionMode {
    /// The CLI's normal permission prompts.
    #[default]
    Ask,
    /// The CLI's auto mode.
    Auto,
    /// No permission prompts at all.
    Skip,
}

impl TerminalPermissionMode {
    /// Reads a persisted value; anything unknown resolves to the most restrictive mode.
    pub fn from_stored(value: &str) -> Self {
        match value {
            "auto" => Self::Auto,
            "skip" => Self::Skip,
            _ => Self::Ask,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_ask_and_resolves_unknown_values_to_ask() {
        use TerminalPermissionMode::{Ask, Auto, Skip};
        assert_eq!(TerminalPermissionMode::default(), Ask);
        assert_eq!(TerminalPermissionMode::from_stored("ask"), Ask);
        assert_eq!(TerminalPermissionMode::from_stored("auto"), Auto);
        assert_eq!(TerminalPermissionMode::from_stored("skip"), Skip);
        for junk in ["", "Skip", "SKIP", " auto", "bypassPermissions", "yolo"] {
            assert_eq!(TerminalPermissionMode::from_stored(junk), Ask, "{junk}");
        }
    }
}
