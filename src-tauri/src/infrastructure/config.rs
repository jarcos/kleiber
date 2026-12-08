use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::application::portfolio::DEFAULT_MAX_PRIORITIZED;
use crate::application::sessions::ProviderRuntimeSettings;
use crate::domain::mcp::{McpServerSpec, ZeroBloatMcpSelector};
use crate::domain::routing::ProviderProfile;

/// UI color theme preference stored in local user settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

fn default_theme() -> ThemeMode {
    ThemeMode::Dark
}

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

/// User-local configuration stored outside Git in `~/.kleiber/config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalConfig {
    #[serde(default = "default_data_dir")]
    pub data_dir: String,
    #[serde(default = "default_theme")]
    pub theme: ThemeMode,
    #[serde(default = "default_preferred_terminal")]
    pub preferred_terminal: PreferredTerminal,
    #[serde(default = "default_max_prioritized")]
    pub max_prioritized_projects: usize,
    #[serde(default = "ProviderProfile::default_reference_profiles")]
    pub providers: Vec<ProviderProfile>,
    #[serde(default = "default_runtime_settings")]
    pub provider_runtime: Vec<ProviderRuntimeSettings>,
    #[serde(default = "ZeroBloatMcpSelector::default_catalog")]
    pub mcp_catalog: Vec<McpServerSpec>,
    #[serde(default = "default_rtk_enabled")]
    pub use_rtk: bool,
    #[serde(default)]
    pub ntfy_topic: Option<String>,
    #[serde(default = "default_ntfy_server")]
    pub ntfy_server: String,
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
            theme: default_theme(),
            preferred_terminal: default_preferred_terminal(),
            max_prioritized_projects: default_max_prioritized(),
            providers: ProviderProfile::default_reference_profiles(),
            provider_runtime: default_runtime_settings(),
            mcp_catalog: ZeroBloatMcpSelector::default_catalog(),
            use_rtk: default_rtk_enabled(),
            ntfy_topic: None,
            ntfy_server: default_ntfy_server(),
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
    }

    #[test]
    fn loads_custom_config_and_expands_user_paths() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-test-config-en-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("config.json");
        fs::write(
            &file,
            r#"{"dataDir":"~/.kleiber-test","maxPrioritizedProjects":2,"useRtk":false}"#,
        )
        .unwrap();

        let cfg = LocalConfig::load_from(&file);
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
}
