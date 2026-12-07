use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// Metadata describing a configured MCP server and its approximate prompt schema cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerSpec {
    pub name: String,
    pub capabilities: Vec<String>,
    pub estimated_schema_tokens: u32,
}

/// Result of surgical MCP selection for a single task session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpSelection {
    pub selected_servers: Vec<String>,
    pub omitted_servers: Vec<String>,
    pub estimated_tokens_saved: u32,
}

/// Selects ONLY MCP servers required by the task's capabilities (defaults to 0 MCPs).
pub struct ZeroBloatMcpSelector;

impl ZeroBloatMcpSelector {
    pub fn select(required_capabilities: &[String], catalog: &[McpServerSpec]) -> McpSelection {
        let required: HashSet<String> = required_capabilities
            .iter()
            .map(|c| c.trim().to_lowercase())
            .filter(|c| !c.is_empty())
            .collect();

        let mut selected_servers = Vec::new();
        let mut omitted_servers = Vec::new();
        let mut estimated_tokens_saved: u32 = 0;

        for server in catalog {
            let needed = !required.is_empty()
                && server
                    .capabilities
                    .iter()
                    .any(|cap| required.contains(&cap.trim().to_lowercase()));

            if needed {
                selected_servers.push(server.name.clone());
            } else {
                omitted_servers.push(server.name.clone());
                estimated_tokens_saved =
                    estimated_tokens_saved.saturating_add(server.estimated_schema_tokens);
            }
        }

        McpSelection {
            selected_servers,
            omitted_servers,
            estimated_tokens_saved,
        }
    }

    /// Reference catalog illustrating typical token footprints when left globally enabled.
    pub fn default_catalog() -> Vec<McpServerSpec> {
        vec![
            McpServerSpec {
                name: "design-canvas".into(),
                capabilities: vec!["design".into(), "ui".into()],
                estimated_schema_tokens: 14_000,
            },
            McpServerSpec {
                name: "browser-automation".into(),
                capabilities: vec!["browser".into(), "e2e".into()],
                estimated_schema_tokens: 16_000,
            },
            McpServerSpec {
                name: "messaging".into(),
                capabilities: vec!["messaging".into()],
                estimated_schema_tokens: 8_000,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_zero_mcps_for_pure_code_tasks_and_reports_token_savings() {
        let catalog = ZeroBloatMcpSelector::default_catalog();
        let selection = ZeroBloatMcpSelector::select(&[], &catalog);

        assert!(selection.selected_servers.is_empty());
        assert_eq!(selection.omitted_servers.len(), 3);
        assert_eq!(selection.estimated_tokens_saved, 38_000);
    }

    #[test]
    fn injects_only_mcps_matching_requested_capabilities() {
        let catalog = ZeroBloatMcpSelector::default_catalog();
        let selection = ZeroBloatMcpSelector::select(&["  DESIGN ".into()], &catalog);

        assert_eq!(selection.selected_servers, vec!["design-canvas"]);
        assert_eq!(
            selection.omitted_servers,
            vec!["browser-automation", "messaging"]
        );
        assert_eq!(selection.estimated_tokens_saved, 24_000);
    }
}
