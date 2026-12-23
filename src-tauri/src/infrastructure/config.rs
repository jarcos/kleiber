use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::application::portfolio::DEFAULT_MAX_PRIORITIZED;
use crate::application::sessions::ProviderRuntimeSettings;
pub use crate::domain::appearance::ThemeMode;
use crate::domain::appearance::{
    clamp_line_height, clamp_terminal_font_size, clamp_ui_font_size, parse_font_family,
    parse_hex_color, AppearanceSettings,
};
use crate::domain::layout::{
    LayoutSettings, PanelLayout, WidthLimits, AGENTS_COLUMN_WIDTH, PROJECTS_SIDEBAR_WIDTH,
};
use crate::domain::mcp::{McpServerSpec, ZeroBloatMcpSelector};
use crate::domain::permission::TerminalPermissionMode;
use crate::domain::routing::ProviderProfile;

/// External terminal emulator used when opening a detached tmux session outside Kleiber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreferredTerminal {
    Auto,
    Iterm,
    Terminal,
    Ghostty,
    Warp,
}

fn default_preferred_terminal() -> PreferredTerminal {
    PreferredTerminal::Auto
}

/// Reads one field, falling back when it is missing or has the wrong shape.
fn field<T: serde::de::DeserializeOwned>(section: &Value, key: &str) -> Option<T> {
    serde_json::from_value(section.get(key)?.clone()).ok()
}

/// Builds valid appearance settings from untrusted JSON, repairing field by field.
pub fn appearance_from_json(value: &Value) -> AppearanceSettings {
    let mut appearance = AppearanceSettings::default();
    let ui = &value["ui"];
    appearance.ui.font_family =
        field::<String>(ui, "fontFamily").and_then(|f| parse_font_family(&f));
    appearance.ui.accent_color =
        field::<String>(ui, "accentColor").and_then(|c| parse_hex_color(&c));
    if let Some(size) = field(ui, "fontSize") {
        appearance.ui.font_size = clamp_ui_font_size(size);
    }
    appearance.ui.theme_mode = field(ui, "themeMode").unwrap_or_default();
    let terminal = &value["terminal"];
    appearance.terminal.font_family =
        field::<String>(terminal, "fontFamily").and_then(|f| parse_font_family(&f));
    if let Some(size) = field(terminal, "fontSize") {
        appearance.terminal.font_size = clamp_terminal_font_size(size);
    }
    if let Some(height) = field(terminal, "lineHeight") {
        appearance.terminal.line_height = clamp_line_height(height);
    }
    appearance.terminal.color_preset = field(terminal, "colorPreset").unwrap_or_default();
    appearance
}

fn panel_from_json(value: &Value, limits: WidthLimits) -> PanelLayout {
    PanelLayout {
        collapsed: field(value, "collapsed").unwrap_or(false),
        width: field::<f64>(value, "width").map_or(limits.default, |w| limits.clamp_raw(w)),
    }
}

/// Builds valid layout settings from untrusted JSON, repairing field by field.
pub fn layout_from_json(value: &Value) -> LayoutSettings {
    LayoutSettings {
        projects_sidebar: panel_from_json(&value["projectsSidebar"], PROJECTS_SIDEBAR_WIDTH),
        agents_column: panel_from_json(&value["agentsColumn"], AGENTS_COLUMN_WIDTH),
    }
}

fn lenient_layout<'de, D: Deserializer<'de>>(deserializer: D) -> Result<LayoutSettings, D::Error> {
    Value::deserialize(deserializer).map(|v| layout_from_json(&v))
}

fn lenient_appearance<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<AppearanceSettings, D::Error> {
    Value::deserialize(deserializer).map(|v| appearance_from_json(&v))
}

fn lenient_permission_mode<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<TerminalPermissionMode, D::Error> {
    Value::deserialize(deserializer)
        .map(|v| TerminalPermissionMode::from_stored(v.as_str().unwrap_or_default()))
}

fn lenient_theme<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ThemeMode, D::Error> {
    Value::deserialize(deserializer).map(|v| serde_json::from_value(v).unwrap_or_default())
}

fn lenient_mcp_catalog<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<McpServerSpec>, D::Error> {
    Value::deserialize(deserializer).map(|v| {
        serde_json::from_value(v).unwrap_or_else(|_| ZeroBloatMcpSelector::default_catalog())
    })
}

/// User-local configuration stored outside Git in `~/.kleiber/config.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalConfig {
    #[serde(default = "default_data_dir")]
    pub data_dir: String,
    #[serde(default)]
    pub default_workspaces_dir: Option<String>,
    #[serde(default, deserialize_with = "lenient_theme")]
    pub theme: ThemeMode,
    /// Its `ui.theme_mode` mirrors `theme`, which stays authoritative.
    #[serde(default, deserialize_with = "lenient_appearance")]
    pub appearance: AppearanceSettings,
    /// Collapsed panels and column widths; owned by `cmd_save_layout`, never the settings form.
    #[serde(default, deserialize_with = "lenient_layout")]
    pub layout: LayoutSettings,
    #[serde(default = "default_preferred_terminal")]
    pub preferred_terminal: PreferredTerminal,
    #[serde(default = "default_max_prioritized")]
    pub max_prioritized_projects: usize,
    #[serde(default = "ProviderProfile::default_reference_profiles")]
    pub providers: Vec<ProviderProfile>,
    #[serde(default = "default_runtime_settings")]
    pub provider_runtime: Vec<ProviderRuntimeSettings>,
    #[serde(
        default = "ZeroBloatMcpSelector::default_catalog",
        deserialize_with = "lenient_mcp_catalog"
    )]
    pub mcp_catalog: Vec<McpServerSpec>,
    #[serde(default = "default_rtk_enabled")]
    pub use_rtk: bool,
    #[serde(default)]
    pub ntfy_topic: Option<String>,
    #[serde(default = "default_ntfy_server")]
    pub ntfy_server: String,
    /// Global limit of simultaneous sessions while God Mode runs (manual sessions count).
    #[serde(default = "default_god_mode_max_concurrent")]
    pub god_mode_max_concurrent: usize,
    /// Permission mode every new interactive agent terminal starts with.
    #[serde(default, deserialize_with = "lenient_permission_mode")]
    pub terminal_permission_mode: TerminalPermissionMode,
}

fn default_god_mode_max_concurrent() -> usize {
    crate::domain::god_mode::DEFAULT_MAX_CONCURRENT_SESSIONS
}

fn default_ntfy_server() -> String {
    "https://ntfy.sh".to_string()
}

fn default_data_dir() -> String {
    "~/.kleiber".to_string()
}

fn default_max_prioritized() -> usize {
    DEFAULT_MAX_PRIORITIZED
}

fn default_rtk_enabled() -> bool {
    true
}

fn default_runtime_settings() -> Vec<ProviderRuntimeSettings> {
    vec![
        ProviderRuntimeSettings {
            provider_id: "claude-personal".to_string(),
            binary: Some("claude".to_string()),
            config_dir: None,
        },
        ProviderRuntimeSettings {
            provider_id: "antigravity".to_string(),
            binary: Some("agy".to_string()),
            config_dir: None,
        },
    ]
}

impl Default for LocalConfig {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir(),
            default_workspaces_dir: None,
            theme: ThemeMode::default(),
            appearance: AppearanceSettings::default(),
            layout: LayoutSettings::default(),
            preferred_terminal: default_preferred_terminal(),
            max_prioritized_projects: default_max_prioritized(),
            providers: ProviderProfile::default_reference_profiles(),
            provider_runtime: default_runtime_settings(),
            mcp_catalog: ZeroBloatMcpSelector::default_catalog(),
            use_rtk: default_rtk_enabled(),
            ntfy_topic: None,
            ntfy_server: default_ntfy_server(),
            god_mode_max_concurrent: default_god_mode_max_concurrent(),
            terminal_permission_mode: TerminalPermissionMode::default(),
        }
    }
}

/// Expands a leading `~/` using the OS home directory.
pub fn expand_user_path(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    } else if path == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
    }
    PathBuf::from(path)
}

impl LocalConfig {
    pub fn default_config_path() -> PathBuf {
        expand_user_path("~/.kleiber/config.json")
    }

    /// Current appearance, including the theme preference.
    pub fn appearance(&self) -> AppearanceSettings {
        let mut appearance = self.appearance.clone();
        appearance.ui.theme_mode = self.theme;
        appearance
    }

    pub fn set_appearance(&mut self, appearance: AppearanceSettings) {
        let appearance = appearance.sanitized();
        self.theme = appearance.ui.theme_mode;
        self.appearance = appearance;
    }

    pub fn set_layout(&mut self, layout: LayoutSettings) {
        self.layout = layout.sanitized();
    }

    pub fn load_from(file_path: &Path) -> Self {
        match fs::read_to_string(file_path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn load_or_default() -> Self {
        Self::load_from(&Self::default_config_path())
    }

    pub fn save_to(&self, file_path: &Path) -> Result<(), String> {
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to prepare '{}': {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize config: {e}"))?;
        fs::write(file_path, json)
            .map_err(|e| format!("failed to write '{}': {e}", file_path.display()))
    }

    pub fn database_path(&self) -> PathBuf {
        expand_user_path(&self.data_dir).join("kleiber.db")
    }

    pub fn logs_dir(&self) -> PathBuf {
        expand_user_path(&self.data_dir).join("logs")
    }

    pub fn ephemeral_mcp_dir(&self) -> PathBuf {
        expand_user_path(&self.data_dir).join("tmp-mcp")
    }

    /// Local handoffs between sessions: `~/.kleiber/handoffs/<project-id>/<task-id>-<reason>-<ts>.md`.
    pub fn handoffs_dir(&self) -> PathBuf {
        expand_user_path(&self.data_dir).join("handoffs")
    }

    /// Images attached to tasks: `~/.kleiber/attachments/<task-id>/<NN>-<name>`.
    pub fn attachments_dir(&self) -> PathBuf {
        expand_user_path(&self.data_dir).join("attachments")
    }

    /// Root of isolated task worktrees: `~/.kleiber/worktrees/<project-id>/<task-id>`.
    pub fn worktrees_dir(&self) -> PathBuf {
        expand_user_path(&self.data_dir).join("worktrees")
    }

    /// Per-project local Markdown memory threads: `~/.kleiber/projects/<project-id>/lead-thread.md`.
    pub fn projects_dir(&self) -> PathBuf {
        expand_user_path(&self.data_dir).join("projects")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_when_file_is_missing() {
        let cfg = LocalConfig::load_from(Path::new("missing-kleiber-config.json"));
        assert_eq!(cfg.data_dir, "~/.kleiber");
        assert_eq!(cfg.max_prioritized_projects, 3);
        assert_eq!(cfg.providers.len(), 2);
        assert!(cfg.use_rtk);
        assert!(cfg.database_path().ends_with("kleiber.db"));
        assert!(cfg.logs_dir().ends_with("logs"));
        assert!(cfg.ephemeral_mcp_dir().ends_with("tmp-mcp"));
        assert!(cfg.worktrees_dir().ends_with("worktrees"));
        assert!(cfg.projects_dir().ends_with("projects"));
        assert!(cfg.handoffs_dir().ends_with("handoffs"));
        assert!(cfg.attachments_dir().ends_with("attachments"));
        assert_eq!(cfg.god_mode_max_concurrent, 2);
    }

    #[test]
    fn loads_custom_config_and_expands_user_paths() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-test-config-en-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("config.json");
        fs::write(
            &file,
            r#"{"dataDir":"~/.kleiber-test","defaultWorkspacesDir":"~/Sites","maxPrioritizedProjects":2,"useRtk":false}"#,
        )
        .unwrap();

        let cfg = LocalConfig::load_from(&file);
        assert_eq!(cfg.default_workspaces_dir.as_deref(), Some("~/Sites"));
        assert_eq!(cfg.max_prioritized_projects, 2);
        assert!(!cfg.use_rtk);
        assert_eq!(cfg.theme, ThemeMode::Dark);
        assert_eq!(cfg.preferred_terminal, PreferredTerminal::Auto);
        assert!(expand_user_path("~/demo").ends_with("demo"));
        assert_eq!(expand_user_path("relative/a"), PathBuf::from("relative/a"));

        let mut updated = cfg.clone();
        updated.theme = ThemeMode::System;
        updated.preferred_terminal = PreferredTerminal::Iterm;
        let saved_path = dir.join("saved.json");
        updated.save_to(&saved_path).unwrap();
        let reloaded = LocalConfig::load_from(&saved_path);
        assert_eq!(reloaded.theme, ThemeMode::System);
        assert_eq!(reloaded.preferred_terminal, PreferredTerminal::Iterm);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn repairs_corrupt_appearance_without_losing_other_settings() {
        use crate::domain::appearance::TerminalPreset;

        let cfg: LocalConfig = serde_json::from_str(
            r##"{"theme":"neon","useRtk":false,"appearance":{
                "ui":{"fontFamily":7,"fontSize":99,"accentColor":"#ABCDEF"},
                "terminal":{"fontFamily":"Monaco","fontSize":"big","lineHeight":1.5,
                            "colorPreset":"gruvbox"}}}"##,
        )
        .unwrap();
        assert!(!cfg.use_rtk);
        let a = cfg.appearance();
        assert_eq!(a.ui.theme_mode, ThemeMode::Dark);
        assert_eq!(a.ui.font_family, None);
        assert_eq!(a.ui.font_size, 18);
        assert_eq!(a.ui.accent_color.as_deref(), Some("#abcdef"));
        assert_eq!(a.terminal.font_family.as_deref(), Some("Monaco"));
        assert_eq!(a.terminal.font_size, 12);
        assert_eq!(a.terminal.line_height, 1.5);
        assert_eq!(a.terminal.color_preset, TerminalPreset::Gruvbox);

        for junk in ["null", "3", r#""x""#, r#"{"ui":[],"terminal":null}"#] {
            let cfg: LocalConfig =
                serde_json::from_str(&format!(r#"{{"appearance":{junk}}}"#)).unwrap();
            assert_eq!(cfg.appearance(), AppearanceSettings::default(), "{junk}");
        }
    }

    #[test]
    fn keeps_the_theme_in_its_original_key() {
        let mut next = AppearanceSettings::default();
        next.ui.theme_mode = ThemeMode::Light;
        next.ui.font_size = 40;
        let mut cfg = LocalConfig::default();
        cfg.set_appearance(next);
        assert_eq!(cfg.theme, ThemeMode::Light);
        assert_eq!(cfg.appearance().ui.theme_mode, ThemeMode::Light);
        assert_eq!(cfg.appearance().ui.font_size, 18);

        let legacy: LocalConfig = serde_json::from_str(r#"{"theme":"system"}"#).unwrap();
        assert_eq!(legacy.appearance().ui.theme_mode, ThemeMode::System);
    }

    #[test]
    fn persists_the_terminal_permission_mode_and_repairs_unknown_values() {
        use crate::domain::permission::TerminalPermissionMode;

        let legacy: LocalConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.terminal_permission_mode, TerminalPermissionMode::Ask);
        for junk in [r#""yolo""#, "7", "null", "{}"] {
            let cfg: LocalConfig = serde_json::from_str(&format!(
                r#"{{"useRtk":false,"terminalPermissionMode":{junk}}}"#
            ))
            .unwrap();
            assert_eq!(
                cfg.terminal_permission_mode,
                TerminalPermissionMode::Ask,
                "{junk}"
            );
            assert!(!cfg.use_rtk);
        }

        let dir = std::env::temp_dir().join(format!("kleiber-test-perm-{}", std::process::id()));
        let file = dir.join("config.json");
        let cfg = LocalConfig {
            terminal_permission_mode: TerminalPermissionMode::Skip,
            ..LocalConfig::default()
        };
        cfg.save_to(&file).unwrap();
        assert!(fs::read_to_string(&file)
            .unwrap()
            .contains(r#""terminalPermissionMode": "skip""#));
        assert_eq!(
            LocalConfig::load_from(&file).terminal_permission_mode,
            TerminalPermissionMode::Skip
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn layout_defaults_when_missing_and_repairs_corrupt_values_field_by_field() {
        let legacy: LocalConfig = serde_json::from_str(r#"{"useRtk":false}"#).unwrap();
        assert_eq!(legacy.layout, LayoutSettings::default());

        let cfg: LocalConfig = serde_json::from_str(
            r#"{"useRtk":false,"layout":{
                "projectsSidebar":{"collapsed":true,"width":9999},
                "agentsColumn":{"collapsed":"yes","width":"wide"}}}"#,
        )
        .unwrap();
        assert!(!cfg.use_rtk);
        assert!(cfg.layout.projects_sidebar.collapsed);
        assert_eq!(cfg.layout.projects_sidebar.width, 420);
        assert!(!cfg.layout.agents_column.collapsed);
        assert_eq!(cfg.layout.agents_column.width, 320);

        for junk in ["null", "3", r#""x""#, "[]", r#"{"projectsSidebar":7}"#] {
            let cfg: LocalConfig =
                serde_json::from_str(&format!(r#"{{"layout":{junk}}}"#)).unwrap();
            assert_eq!(cfg.layout, LayoutSettings::default(), "{junk}");
        }
    }

    #[test]
    fn layout_round_trips_through_the_config_file() {
        let dir = std::env::temp_dir().join(format!("kleiber-test-layout-{}", std::process::id()));
        let file = dir.join("config.json");
        let mut cfg = LocalConfig::default();
        let mut layout = LayoutSettings::default();
        layout.agents_column.collapsed = true;
        layout.projects_sidebar.width = 5;
        cfg.set_layout(layout);
        assert_eq!(cfg.layout.projects_sidebar.width, 180);
        cfg.save_to(&file).unwrap();
        let reloaded = LocalConfig::load_from(&file);
        assert!(reloaded.layout.agents_column.collapsed);
        assert_eq!(reloaded.layout.projects_sidebar.width, 180);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mcp_catalog_round_trips_stdio_fields_and_repairs_corrupt_values() {
        let dir = std::env::temp_dir().join(format!("kleiber-test-mcp-cfg-{}", std::process::id()));
        let file = dir.join("config.json");
        let mut cfg = LocalConfig::default();
        cfg.mcp_catalog.push(McpServerSpec {
            name: "acme-tracker".into(),
            capabilities: vec!["tracker".into()],
            estimated_schema_tokens: 12_000,
            projects: vec!["acme-backoffice".into()],
            command: Some("~/.local/bin/uvx".into()),
            args: vec!["mcp-tracker".into()],
            env_file: Some("~/.config/kleiber/tracker.env".into()),
        });
        cfg.save_to(&file).unwrap();

        let reloaded = LocalConfig::load_from(&file);
        let entry = reloaded
            .mcp_catalog
            .iter()
            .find(|s| s.name == "acme-tracker")
            .unwrap();
        assert_eq!(entry.projects, vec!["acme-backoffice"]);
        assert_eq!(entry.command.as_deref(), Some("~/.local/bin/uvx"));
        assert_eq!(entry.args, vec!["mcp-tracker"]);
        assert_eq!(
            entry.env_file.as_deref(),
            Some("~/.config/kleiber/tracker.env")
        );

        let corrupt: LocalConfig =
            serde_json::from_str(r#"{"useRtk":false,"mcpCatalog":"bad"}"#).unwrap();
        assert!(!corrupt.use_rtk);
        assert_eq!(corrupt.mcp_catalog, ZeroBloatMcpSelector::default_catalog());

        let _ = fs::remove_dir_all(&dir);
    }
}
