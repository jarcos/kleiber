use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Domain invariant errors for MCP catalog registration and validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum McpCatalogError {
    #[error("MCP server name cannot be empty")]
    EmptyName,
    #[error("MCP server name '{name}' contains invalid control characters")]
    InvalidName { name: String },
    #[error("MCP server '{name}' defines args or env_file without a stdio command")]
    CommandRequiredForStdioFields { name: String },
    #[error("MCP server '{name}' has invalid control characters in '{field}'")]
    InvalidPathField { name: String, field: &'static str },
    #[error("duplicate MCP server name '{name}' in catalog")]
    DuplicateServer { name: String },
    #[error("MCP server '{name}' was not found in catalog")]
    ServerNotFound { name: String },
}

/// Metadata and optional stdio launch definition for a configured MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerSpec {
    pub name: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default, alias = "estimatedSchemaTokens")]
    pub estimated_schema_tokens: u32,
    /// Project IDs or names where this MCP server is always enabled.
    /// When non-empty, only matching projects receive this server.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
    /// Stdio command executable (e.g. `"npx"`, `"~/.local/bin/uvx"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Command-line arguments passed to `command`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// Path to a `.env` file loaded at server launch (path-only; contents are never copied).
    #[serde(default, alias = "envFile", skip_serializing_if = "Option::is_none")]
    pub env_file: Option<String>,
}

fn dedupe_trimmed_case_insensitive(values: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in values {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn normalize_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl McpServerSpec {
    /// True when this entry includes a stdio command Kleiber can materialize into an MCP config.
    pub fn is_runnable(&self) -> bool {
        self.command
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
    }

    /// Returns a normalized copy with trimmed names/paths and deduplicated lists.
    pub fn sanitized(&self) -> Self {
        Self {
            name: self.name.trim().to_string(),
            capabilities: dedupe_trimmed_case_insensitive(&self.capabilities),
            estimated_schema_tokens: self.estimated_schema_tokens,
            projects: dedupe_trimmed_case_insensitive(&self.projects),
            command: normalize_opt(self.command.as_deref()),
            args: self.args.clone(),
            env_file: normalize_opt(self.env_file.as_deref()),
        }
    }

    /// Validates domain invariants and returns the sanitized specification.
    pub fn validate(&self) -> Result<Self, McpCatalogError> {
        let clean = self.sanitized();
        if clean.name.is_empty() {
            return Err(McpCatalogError::EmptyName);
        }
        if clean.name.chars().any(char::is_control) {
            return Err(McpCatalogError::InvalidName { name: clean.name });
        }
        if let Some(cmd) = clean.command.as_deref() {
            if cmd.chars().any(char::is_control) {
                return Err(McpCatalogError::InvalidPathField {
                    name: clean.name,
                    field: "command",
                });
            }
        }
        if let Some(env_file) = clean.env_file.as_deref() {
            if env_file.chars().any(char::is_control) {
                return Err(McpCatalogError::InvalidPathField {
                    name: clean.name,
                    field: "env_file",
                });
            }
        }
        if !clean.is_runnable() && (!clean.args.is_empty() || clean.env_file.is_some()) {
            return Err(McpCatalogError::CommandRequiredForStdioFields { name: clean.name });
        }
        Ok(clean)
    }

    fn has_project_scope(&self) -> bool {
        self.projects.iter().any(|p| !p.trim().is_empty())
    }

    fn matches_project(&self, project_keys: &[String]) -> bool {
        if project_keys.is_empty() {
            return false;
        }
        self.projects.iter().any(|p| {
            let normalized = p.trim().to_lowercase();
            !normalized.is_empty() && project_keys.iter().any(|k| k == &normalized)
        })
    }
}

/// Context for surgical MCP selection (project identity + explicit task capabilities).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct McpSelectionContext<'a> {
    pub project_id: Option<&'a str>,
    pub project_name: Option<&'a str>,
    pub required_capabilities: &'a [String],
}

/// Result of surgical MCP selection for a single task session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpSelection {
    pub selected_servers: Vec<String>,
    pub omitted_servers: Vec<String>,
    pub estimated_tokens_saved: u32,
}

/// Selects ONLY MCP servers required by the project scope or task capabilities (defaults to 0 MCPs).
pub struct ZeroBloatMcpSelector;

impl ZeroBloatMcpSelector {
    pub fn select(required_capabilities: &[String], catalog: &[McpServerSpec]) -> McpSelection {
        let context = McpSelectionContext {
            project_id: None,
            project_name: None,
            required_capabilities,
        };
        Self::select_for_context(&context, catalog)
    }

    pub fn select_for_context(
        context: &McpSelectionContext<'_>,
        catalog: &[McpServerSpec],
    ) -> McpSelection {
        Self::select_with_specs(context, catalog).0
    }

    /// Returns both the selection summary and the concrete `McpServerSpec` list for selected servers.
    pub fn select_with_specs(
        context: &McpSelectionContext<'_>,
        catalog: &[McpServerSpec],
    ) -> (McpSelection, Vec<McpServerSpec>) {
        let required: HashSet<String> = context
            .required_capabilities
            .iter()
            .map(|c| c.trim().to_lowercase())
            .filter(|c| !c.is_empty())
            .collect();

        let project_keys: Vec<String> = [context.project_id, context.project_name]
            .into_iter()
            .flatten()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let mut selected_servers = Vec::new();
        let mut selected_specs = Vec::new();
        let mut omitted_servers = Vec::new();
        let mut estimated_tokens_saved: u32 = 0;

        for server in catalog {
            let needed = if server.has_project_scope() {
                server.matches_project(&project_keys)
            } else {
                !required.is_empty()
                    && server
                        .capabilities
                        .iter()
                        .any(|cap| required.contains(&cap.trim().to_lowercase()))
            };

            if needed {
                selected_servers.push(server.name.clone());
                selected_specs.push(server.clone());
            } else {
                omitted_servers.push(server.name.clone());
                estimated_tokens_saved =
                    estimated_tokens_saved.saturating_add(server.estimated_schema_tokens);
            }
        }

        (
            McpSelection {
                selected_servers,
                omitted_servers,
                estimated_tokens_saved,
            },
            selected_specs,
        )
    }

    /// Validates every entry in a catalog and ensures server names are unique (case-insensitive).
    pub fn validate_catalog(
        catalog: &[McpServerSpec],
    ) -> Result<Vec<McpServerSpec>, McpCatalogError> {
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(catalog.len());
        for spec in catalog {
            let valid = spec.validate()?;
            let key = valid.name.to_lowercase();
            if !seen.insert(key) {
                return Err(McpCatalogError::DuplicateServer { name: valid.name });
            }
            out.push(valid);
        }
        Ok(out)
    }

    /// Inserts or replaces an MCP server definition in the catalog by name (case-insensitive).
    pub fn upsert_server(
        catalog: &[McpServerSpec],
        spec: McpServerSpec,
    ) -> Result<Vec<McpServerSpec>, McpCatalogError> {
        let valid = spec.validate()?;
        let target_key = valid.name.to_lowercase();
        let mut next = catalog.to_vec();
        if let Some(existing) = next
            .iter_mut()
            .find(|s| s.name.trim().to_lowercase() == target_key)
        {
            *existing = valid;
        } else {
            next.push(valid);
        }
        Ok(next)
    }

    /// Removes an MCP server definition from the catalog by name (case-insensitive).
    pub fn remove_server(
        catalog: &[McpServerSpec],
        name: &str,
    ) -> Result<Vec<McpServerSpec>, McpCatalogError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(McpCatalogError::EmptyName);
        }
        let target_key = trimmed.to_lowercase();
        let mut next = Vec::with_capacity(catalog.len());
        let mut removed = false;
        for spec in catalog {
            if spec.name.trim().to_lowercase() == target_key {
                removed = true;
            } else {
                next.push(spec.clone());
            }
        }
        if !removed {
            return Err(McpCatalogError::ServerNotFound {
                name: trimmed.to_string(),
            });
        }
        Ok(next)
    }

    /// Reference catalog illustrating typical token footprints when left globally enabled.
    pub fn default_catalog() -> Vec<McpServerSpec> {
        vec![
            McpServerSpec {
                name: "design-canvas".into(),
                capabilities: vec!["design".into(), "ui".into()],
                estimated_schema_tokens: 14_000,
                projects: vec![],
                command: None,
                args: vec![],
                env_file: None,
            },
            McpServerSpec {
                name: "browser-automation".into(),
                capabilities: vec!["browser".into(), "e2e".into()],
                estimated_schema_tokens: 16_000,
                projects: vec![],
                command: None,
                args: vec![],
                env_file: None,
            },
            McpServerSpec {
                name: "messaging".into(),
                capabilities: vec!["messaging".into()],
                estimated_schema_tokens: 8_000,
                projects: vec![],
                command: None,
                args: vec![],
                env_file: None,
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

    #[test]
    fn selects_project_scoped_mcp_only_for_matching_projects_and_spares_others() {
        let mut catalog = ZeroBloatMcpSelector::default_catalog();
        catalog.push(McpServerSpec {
            name: "issue-tracker".into(),
            capabilities: vec!["tracker".into()],
            estimated_schema_tokens: 12_000,
            projects: vec!["acme-backoffice".into()],
            command: Some("~/.local/bin/uvx".into()),
            args: vec!["mcp-tracker".into()],
            env_file: Some("~/.config/kleiber/tracker.env".into()),
        });

        let matching = McpSelectionContext {
            project_id: Some("acme-backoffice"),
            project_name: Some("Acme Backoffice"),
            required_capabilities: &[],
        };
        let (sel, specs) = ZeroBloatMcpSelector::select_with_specs(&matching, &catalog);
        assert_eq!(sel.selected_servers, vec!["issue-tracker"]);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].command.as_deref(), Some("~/.local/bin/uvx"));
        assert_eq!(
            specs[0].env_file.as_deref(),
            Some("~/.config/kleiber/tracker.env")
        );
        assert_eq!(sel.estimated_tokens_saved, 38_000);

        // Matches by project name case-insensitively too.
        let by_name_catalog = vec![McpServerSpec {
            name: "named-mcp".into(),
            capabilities: vec![],
            estimated_schema_tokens: 5_000,
            projects: vec!["  Acme Backoffice ".into()],
            command: Some("npx".into()),
            args: vec!["-y".into(), "demo-mcp".into()],
            env_file: None,
        }];
        let by_name = ZeroBloatMcpSelector::select_for_context(&matching, &by_name_catalog);
        assert_eq!(by_name.selected_servers, vec!["named-mcp"]);

        // Other projects never receive the project-scoped server or its token cost,
        // even if they request its capability.
        let caps = vec!["tracker".to_string()];
        let other = McpSelectionContext {
            project_id: Some("other-app"),
            project_name: Some("Other App"),
            required_capabilities: &caps,
        };
        let (other_sel, other_specs) = ZeroBloatMcpSelector::select_with_specs(&other, &catalog);
        assert!(other_sel.selected_servers.is_empty());
        assert!(other_specs.is_empty());
        assert!(other_sel
            .omitted_servers
            .contains(&"issue-tracker".to_string()));
        assert_eq!(other_sel.estimated_tokens_saved, 50_000);
    }

    #[test]
    fn validates_and_mutates_mcp_catalog_entries_with_domain_invariants() {
        let valid = McpServerSpec {
            name: "  issue-tracker ".into(),
            capabilities: vec![" tracker ".into(), "tracker".into(), "  ".into()],
            estimated_schema_tokens: 12_000,
            projects: vec![" acme-backoffice ".into(), "ACME-BACKOFFICE".into()],
            command: Some("  uvx  ".into()),
            args: vec!["mcp-tracker".into()],
            env_file: Some(" ~/.config/tracker.env ".into()),
        };
        let sanitized = valid.validate().unwrap();
        assert_eq!(sanitized.name, "issue-tracker");
        assert_eq!(sanitized.capabilities, vec!["tracker"]);
        assert_eq!(sanitized.projects, vec!["acme-backoffice"]);
        assert_eq!(sanitized.command.as_deref(), Some("uvx"));
        assert_eq!(sanitized.env_file.as_deref(), Some("~/.config/tracker.env"));
        assert!(sanitized.is_runnable());

        // Rejects empty name, control characters, and args/env_file without command.
        assert_eq!(
            McpServerSpec {
                name: "   ".into(),
                ..sanitized.clone()
            }
            .validate(),
            Err(McpCatalogError::EmptyName)
        );
        assert!(matches!(
            McpServerSpec {
                name: "bad\nname".into(),
                ..sanitized.clone()
            }
            .validate(),
            Err(McpCatalogError::InvalidName { .. })
        ));
        assert!(matches!(
            McpServerSpec {
                command: None,
                ..sanitized.clone()
            }
            .validate(),
            Err(McpCatalogError::CommandRequiredForStdioFields { .. })
        ));
        assert!(matches!(
            McpServerSpec {
                command: Some("bad\ncmd".into()),
                ..sanitized.clone()
            }
            .validate(),
            Err(McpCatalogError::InvalidPathField {
                field: "command",
                ..
            })
        ));
        assert!(matches!(
            McpServerSpec {
                env_file: Some("bad\npath".into()),
                ..sanitized.clone()
            }
            .validate(),
            Err(McpCatalogError::InvalidPathField {
                field: "env_file",
                ..
            })
        ));

        // Upsert adds and then updates in place by name; remove deletes cleanly.
        let base = ZeroBloatMcpSelector::default_catalog();
        let added = ZeroBloatMcpSelector::upsert_server(&base, sanitized.clone()).unwrap();
        assert_eq!(added.len(), base.len() + 1);
        let mut updated_spec = sanitized.clone();
        updated_spec.estimated_schema_tokens = 15_000;
        let updated = ZeroBloatMcpSelector::upsert_server(&added, updated_spec).unwrap();
        assert_eq!(updated.len(), base.len() + 1);
        assert_eq!(
            updated
                .iter()
                .find(|s| s.name == "issue-tracker")
                .unwrap()
                .estimated_schema_tokens,
            15_000
        );
        let removed = ZeroBloatMcpSelector::remove_server(&updated, "issue-tracker").unwrap();
        assert_eq!(removed.len(), base.len());
        assert_eq!(
            ZeroBloatMcpSelector::remove_server(&removed, "   "),
            Err(McpCatalogError::EmptyName)
        );
        assert!(matches!(
            ZeroBloatMcpSelector::remove_server(&removed, "missing"),
            Err(McpCatalogError::ServerNotFound { .. })
        ));

        // Catalog validation accepts unique entries and rejects duplicate names.
        assert_eq!(
            ZeroBloatMcpSelector::validate_catalog(&updated)
                .unwrap()
                .len(),
            updated.len()
        );
        assert!(matches!(
            ZeroBloatMcpSelector::validate_catalog(&[sanitized.clone(), sanitized]),
            Err(McpCatalogError::DuplicateServer { .. })
        ));
    }

    #[test]
    fn deserializes_legacy_and_camelcase_alias_mcp_specs() {
        let legacy: McpServerSpec = serde_json::from_str(
            r#"{"name":"design-canvas","capabilities":["design"],"estimated_schema_tokens":14000}"#,
        )
        .unwrap();
        assert_eq!(legacy.name, "design-canvas");
        assert!(legacy.projects.is_empty());
        assert_eq!(legacy.command, None);
        assert!(legacy.args.is_empty());
        assert_eq!(legacy.env_file, None);
        assert!(!legacy.is_runnable());

        let aliased: McpServerSpec = serde_json::from_str(
            r#"{"name":"tracker","command":"uvx","args":["mcp-x"],"envFile":"~/.env","projects":["app"],"estimatedSchemaTokens":9000}"#,
        )
        .unwrap();
        assert_eq!(aliased.env_file.as_deref(), Some("~/.env"));
        assert_eq!(aliased.estimated_schema_tokens, 9000);
        assert_eq!(aliased.projects, vec!["app"]);
    }
}
