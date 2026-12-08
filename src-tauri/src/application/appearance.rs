//! Appearance use cases.

use crate::application::ports::SystemFontCatalog;
use crate::domain::appearance::{catalog_font_families, FontFamily};

/// Installed font families, deduplicated and sorted.
pub fn list_system_fonts(fonts: &dyn SystemFontCatalog) -> Result<Vec<FontFamily>, String> {
    fonts.installed_faces().map(catalog_font_families)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeFonts(Result<Vec<FontFamily>, String>);

    impl SystemFontCatalog for FakeFonts {
        fn installed_faces(&self) -> Result<Vec<FontFamily>, String> {
            self.0.clone()
        }
    }

    #[test]
    fn lists_a_clean_catalog_and_propagates_failures() {
        let face = FontFamily {
            family: "Menlo".into(),
            monospaced: true,
        };
        let ok = FakeFonts(Ok(vec![face.clone(), face.clone()]));
        assert_eq!(list_system_fonts(&ok).unwrap(), vec![face]);
        let broken = FakeFonts(Err("no fonts".into()));
        assert_eq!(list_system_fonts(&broken).unwrap_err(), "no fonts");
    }
}
