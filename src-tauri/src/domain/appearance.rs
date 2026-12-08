//! Appearance preferences for the app UI and the embedded terminal.

use serde::{Deserialize, Serialize};

const UI_FONT_SIZE: (u16, u16, u16) = (11, 18, 13);
const TERMINAL_FONT_SIZE: (u16, u16, u16) = (9, 24, 12);
const LINE_HEIGHT: (f64, f64, f64) = (1.0, 2.0, 1.32);
const MAX_FONT_NAME_CHARS: usize = 100;

/// Light/dark preference; `System` follows the operating system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

/// Built-in terminal palettes, each with a light and a dark variant.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalPreset {
    #[default]
    Kleiber,
    Solarized,
    Gruvbox,
    Dracula,
    HighContrast,
}

/// Typography and colors of the app UI. `None` keeps the built-in look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiAppearance {
    pub font_family: Option<String>,
    pub font_size: u16,
    pub theme_mode: ThemeMode,
    pub accent_color: Option<String>,
}

/// Typography and colors of the embedded terminal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalAppearance {
    pub font_family: Option<String>,
    pub font_size: u16,
    pub line_height: f64,
    pub color_preset: TerminalPreset,
}

/// Validated appearance preferences.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppearanceSettings {
    pub ui: UiAppearance,
    pub terminal: TerminalAppearance,
}

impl Default for UiAppearance {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size: UI_FONT_SIZE.2,
            theme_mode: ThemeMode::default(),
            accent_color: None,
        }
    }
}

impl Default for TerminalAppearance {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size: TERMINAL_FONT_SIZE.2,
            line_height: LINE_HEIGHT.2,
            color_preset: TerminalPreset::default(),
        }
    }
}

impl AppearanceSettings {
    /// Returns a copy that satisfies every invariant.
    pub fn sanitized(mut self) -> Self {
        self.ui.font_family = self.ui.font_family.as_deref().and_then(parse_font_family);
        self.ui.font_size = clamp_ui_font_size(self.ui.font_size.into());
        self.ui.accent_color = self.ui.accent_color.as_deref().and_then(parse_hex_color);
        let terminal = &mut self.terminal;
        terminal.font_family = terminal.font_family.as_deref().and_then(parse_font_family);
        terminal.font_size = clamp_terminal_font_size(terminal.font_size.into());
        terminal.line_height = clamp_line_height(terminal.line_height);
        self
    }
}

fn clamp_size(value: f64, (min, max, default): (u16, u16, u16)) -> u16 {
    if value.is_finite() {
        value.round().clamp(min.into(), max.into()) as u16
    } else {
        default
    }
}

pub fn clamp_ui_font_size(value: f64) -> u16 {
    clamp_size(value, UI_FONT_SIZE)
}

pub fn clamp_terminal_font_size(value: f64) -> u16 {
    clamp_size(value, TERMINAL_FONT_SIZE)
}

pub fn clamp_line_height(value: f64) -> f64 {
    let (min, max, default) = LINE_HEIGHT;
    if value.is_finite() {
        (value.clamp(min, max) * 100.0).round() / 100.0
    } else {
        default
    }
}

/// Accepts `#rrggbb` and normalizes it to lowercase.
pub fn parse_hex_color(value: &str) -> Option<String> {
    let value = value.trim();
    let digits = value.strip_prefix('#')?;
    (digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| value.to_ascii_lowercase())
}

/// Accepts a font family name that is safe to quote inside a CSS font stack.
pub fn parse_font_family(value: &str) -> Option<String> {
    let name = value.trim();
    let unsafe_char = |c: char| c.is_control() || "\"';{}\\".contains(c);
    (!name.is_empty() && name.chars().count() <= MAX_FONT_NAME_CHARS && !name.contains(unsafe_char))
        .then(|| name.to_string())
}

/// An installed font family.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontFamily {
    pub family: String,
    pub monospaced: bool,
}

/// Collapses font faces into unique, visible families sorted case-insensitively.
/// A family is monospaced when any of its faces is.
pub fn catalog_font_families(faces: Vec<FontFamily>) -> Vec<FontFamily> {
    let mut families = std::collections::BTreeMap::new();
    for face in faces {
        let name = face.family.trim();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        *families
            .entry((name.to_lowercase(), name.to_string()))
            .or_insert(false) |= face.monospaced;
    }
    families
        .into_iter()
        .map(|((_, family), monospaced)| FontFamily { family, monospaced })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_describe_the_original_look() {
        let a = AppearanceSettings::default();
        assert_eq!(a.ui.theme_mode, ThemeMode::Dark);
        assert_eq!(a.ui.font_family, None);
        assert_eq!(a.ui.font_size, 13);
        assert_eq!(a.ui.accent_color, None);
        assert_eq!(a.terminal.font_family, None);
        assert_eq!(a.terminal.font_size, 12);
        assert_eq!(a.terminal.line_height, 1.32);
        assert_eq!(a.terminal.color_preset, TerminalPreset::Kleiber);
        assert_eq!(a.clone().sanitized(), a);
    }

    #[test]
    fn sizes_are_clamped_to_their_ranges() {
        assert_eq!(clamp_ui_font_size(1.0), 11);
        assert_eq!(clamp_ui_font_size(99.0), 18);
        assert_eq!(clamp_ui_font_size(14.4), 14);
        assert_eq!(clamp_ui_font_size(f64::NAN), 13);
        assert_eq!(clamp_terminal_font_size(-3.0), 9);
        assert_eq!(clamp_terminal_font_size(80.0), 24);
        assert_eq!(clamp_terminal_font_size(f64::INFINITY), 12);
        assert_eq!(clamp_line_height(0.2), 1.0);
        assert_eq!(clamp_line_height(9.0), 2.0);
        assert_eq!(clamp_line_height(1.4000001), 1.4);
        assert_eq!(clamp_line_height(f64::NAN), 1.32);
    }

    #[test]
    fn colors_must_be_six_digit_hex() {
        assert_eq!(parse_hex_color(" #AbCdEf "), Some("#abcdef".to_string()));
        for bad in ["", "red", "#fff", "#12345g", "123456", "#1234567", "#ñññ"] {
            assert_eq!(parse_hex_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn unusable_font_names_fall_back_to_the_default() {
        assert_eq!(parse_font_family("  Menlo "), Some("Menlo".to_string()));
        let long = "a".repeat(101);
        for bad in [
            "", "   ", "a\"b", "a;b", "a{b", "a}b", "a\\b", "a\nb", &long,
        ] {
            assert_eq!(parse_font_family(bad), None, "{bad}");
        }
    }

    #[test]
    fn sanitized_repairs_every_field() {
        let mut a = AppearanceSettings::default();
        a.ui.font_family = Some(" ".into());
        a.ui.font_size = 200;
        a.ui.accent_color = Some("nope".into());
        a.terminal.font_family = Some("Monaco".into());
        a.terminal.font_size = 1;
        a.terminal.line_height = 7.0;
        let s = a.sanitized();
        assert_eq!(s.ui.font_family, None);
        assert_eq!(s.ui.font_size, 18);
        assert_eq!(s.ui.accent_color, None);
        assert_eq!(s.terminal.font_family.as_deref(), Some("Monaco"));
        assert_eq!(s.terminal.font_size, 9);
        assert_eq!(s.terminal.line_height, 2.0);
    }

    #[test]
    fn font_catalog_is_deduplicated_sorted_and_flags_monospace() {
        let face = |family: &str, monospaced| FontFamily {
            family: family.to_string(),
            monospaced,
        };
        let catalog = catalog_font_families(vec![
            face("menlo", false),
            face("Arial", false),
            face("menlo", true),
            face(".SF Hidden", true),
            face("  ", false),
            face("Zapfino", false),
        ]);
        assert_eq!(
            catalog,
            vec![
                face("Arial", false),
                face("menlo", true),
                face("Zapfino", false)
            ]
        );
    }
}
