//! Window layout preferences: which side panels are collapsed and how wide they are.

use serde::{Deserialize, Serialize};

/// Inclusive width range of a resizable panel, in CSS pixels, plus its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidthLimits {
    pub min: u32,
    pub max: u32,
    pub default: u32,
}

impl WidthLimits {
    /// Clamps a requested width into range.
    pub fn clamp(self, width: u32) -> u32 {
        width.clamp(self.min, self.max)
    }

    /// Clamps a raw number from untrusted input; anything non-finite uses the default.
    pub fn clamp_raw(self, width: f64) -> u32 {
        if !width.is_finite() {
            return self.default;
        }
        let rounded = width.round().clamp(0.0, f64::from(u32::MAX)) as u32;
        self.clamp(rounded)
    }
}

pub const PROJECTS_SIDEBAR_WIDTH: WidthLimits = WidthLimits {
    min: 180,
    max: 420,
    default: 248,
};
pub const AGENTS_COLUMN_WIDTH: WidthLimits = WidthLimits {
    min: 240,
    max: 560,
    default: 320,
};

/// One side panel: collapsed into a rail or expanded at `width`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelLayout {
    pub collapsed: bool,
    pub width: u32,
}

impl PanelLayout {
    pub fn with_default(limits: WidthLimits) -> Self {
        Self {
            collapsed: false,
            width: limits.default,
        }
    }
}

/// Validated layout preferences, persisted under `layout` in `config.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSettings {
    pub projects_sidebar: PanelLayout,
    pub agents_column: PanelLayout,
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self {
            projects_sidebar: PanelLayout::with_default(PROJECTS_SIDEBAR_WIDTH),
            agents_column: PanelLayout::with_default(AGENTS_COLUMN_WIDTH),
        }
    }
}

impl LayoutSettings {
    /// Returns the same preferences with every width inside its limits.
    pub fn sanitized(self) -> Self {
        Self {
            projects_sidebar: PanelLayout {
                width: PROJECTS_SIDEBAR_WIDTH.clamp(self.projects_sidebar.width),
                ..self.projects_sidebar
            },
            agents_column: PanelLayout {
                width: AGENTS_COLUMN_WIDTH.clamp(self.agents_column.width),
                ..self.agents_column
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_expanded_at_the_default_widths() {
        let layout = LayoutSettings::default();
        assert!(!layout.projects_sidebar.collapsed);
        assert_eq!(layout.projects_sidebar.width, 248);
        assert!(!layout.agents_column.collapsed);
        assert_eq!(layout.agents_column.width, 320);
    }

    #[test]
    fn clamps_widths_into_their_limits() {
        assert_eq!(PROJECTS_SIDEBAR_WIDTH.clamp(10), 180);
        assert_eq!(PROJECTS_SIDEBAR_WIDTH.clamp(9999), 420);
        assert_eq!(PROJECTS_SIDEBAR_WIDTH.clamp(300), 300);
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp(0), 240);
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp(u32::MAX), 560);
    }

    #[test]
    fn raw_widths_round_clamp_and_fall_back_when_not_finite() {
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp_raw(300.4), 300);
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp_raw(300.6), 301);
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp_raw(-5.0), 240);
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp_raw(1e12), 560);
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp_raw(f64::NAN), 320);
        assert_eq!(AGENTS_COLUMN_WIDTH.clamp_raw(f64::INFINITY), 320);
    }

    #[test]
    fn sanitizing_repairs_widths_and_keeps_collapsed_flags() {
        let layout = LayoutSettings {
            projects_sidebar: PanelLayout {
                collapsed: true,
                width: 1,
            },
            agents_column: PanelLayout {
                collapsed: false,
                width: 5000,
            },
        }
        .sanitized();
        assert!(layout.projects_sidebar.collapsed);
        assert_eq!(layout.projects_sidebar.width, 180);
        assert!(!layout.agents_column.collapsed);
        assert_eq!(layout.agents_column.width, 560);
    }
}
