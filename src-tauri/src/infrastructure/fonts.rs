//! CoreText adapter for the installed system fonts (macOS).

use crate::application::ports::SystemFontCatalog;
use crate::domain::appearance::FontFamily;

pub struct SystemFonts;

impl SystemFontCatalog for SystemFonts {
    #[cfg(target_os = "macos")]
    fn installed_faces(&self) -> Result<Vec<FontFamily>, String> {
        use core_text::font_descriptor::{SymbolicTraitAccessors, TraitAccessors};

        let descriptors = core_text::font_collection::create_for_all_families()
            .get_descriptors()
            .ok_or("CoreText returned no installed fonts")?;
        Ok(descriptors
            .iter()
            .map(|face| FontFamily {
                family: face.family_name(),
                monospaced: face.traits().symbolic_traits().is_monospace(),
            })
            .collect())
    }

    #[cfg(not(target_os = "macos"))]
    fn installed_faces(&self) -> Result<Vec<FontFamily>, String> {
        Ok(Vec::new())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::application::appearance::list_system_fonts;

    #[test]
    fn reads_installed_families_with_monospace_flags() {
        let fonts = list_system_fonts(&SystemFonts).unwrap();
        let find = |name: &str| fonts.iter().find(|f| f.family == name);
        assert!(find("Menlo").expect("Menlo ships with macOS").monospaced);
        assert!(
            !find("Helvetica")
                .expect("Helvetica ships with macOS")
                .monospaced
        );
    }
}
