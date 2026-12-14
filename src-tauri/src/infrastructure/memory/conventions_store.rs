use std::fs;

use crate::application::ports::ConventionsStore;
use crate::domain::conventions::merge_exclude_patterns;
use crate::infrastructure::config::expand_user_path;

/// Canonical cross-project conventions, embedded at build time so packaged apps carry them.
pub const KLEIBER_CONVENTIONS_TEMPLATE: &str =
    include_str!("../../../../docs/conventions/KLEIBER.md");

/// Filesystem adapter writing `KLEIBER.md` and `.git/info/exclude` inside a project.
pub struct FsConventionsStore;

impl ConventionsStore for FsConventionsStore {
    fn has_conventions(&self, project_path: &str) -> bool {
        expand_user_path(project_path).join("KLEIBER.md").exists()
    }

    fn write_conventions(&self, project_path: &str, content: &str) -> Result<(), String> {
        let path = expand_user_path(project_path).join("KLEIBER.md");
        fs::write(&path, content).map_err(|e| format!("failed to write '{}': {e}", path.display()))
    }

    fn exclude_from_git(&self, project_path: &str, patterns: &[&str]) -> Result<(), String> {
        let git_dir = expand_user_path(project_path).join(".git");
        if !git_dir.is_dir() {
            return Err(format!(
                "cannot keep Kleiber files out of Git: '{}' is not a .git directory",
                git_dir.display()
            ));
        }
        let info_dir = git_dir.join("info");
        fs::create_dir_all(&info_dir)
            .map_err(|e| format!("failed to prepare '{}': {e}", info_dir.display()))?;
        let exclude = info_dir.join("exclude");
        let existing = if exclude.exists() {
            fs::read_to_string(&exclude)
                .map_err(|e| format!("failed to read '{}': {e}", exclude.display()))?
        } else {
            String::new()
        };
        match merge_exclude_patterns(&existing, patterns) {
            None => Ok(()),
            Some(merged) => fs::write(&exclude, merged)
                .map_err(|e| format!("failed to write '{}': {e}", exclude.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::conventions::{PROFILE_END_MARKER, PROFILE_START_MARKER};

    #[test]
    fn embeds_the_canonical_template_with_profile_markers() {
        assert!(KLEIBER_CONVENTIONS_TEMPLATE.starts_with("# KLEIBER.md"));
        assert!(KLEIBER_CONVENTIONS_TEMPLATE.contains(PROFILE_START_MARKER));
        assert!(KLEIBER_CONVENTIONS_TEMPLATE.contains(PROFILE_END_MARKER));
    }

    #[test]
    fn writes_conventions_and_merges_git_excludes_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "kleiber-conventions-fs-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let dir_str = dir.to_str().unwrap();
        let store = FsConventionsStore;

        assert!(!store.has_conventions(dir_str));
        store.write_conventions(dir_str, "# KLEIBER.md\n").unwrap();
        assert!(store.has_conventions(dir_str));
        assert_eq!(
            fs::read_to_string(dir.join("KLEIBER.md")).unwrap(),
            "# KLEIBER.md\n"
        );

        let not_git = store
            .exclude_from_git(dir_str, &["KLEIBER.md"])
            .unwrap_err();
        assert!(not_git.contains("not a .git directory"));

        fs::create_dir_all(dir.join(".git")).unwrap();
        store
            .exclude_from_git(dir_str, &["KLEIBER.md", "MEMORY.md"])
            .unwrap();
        store
            .exclude_from_git(dir_str, &["KLEIBER.md", "MEMORY.md"])
            .unwrap();
        assert_eq!(
            fs::read_to_string(dir.join(".git/info/exclude")).unwrap(),
            "KLEIBER.md\nMEMORY.md\n"
        );

        let write_err = store
            .write_conventions(dir.join("missing").to_str().unwrap(), "x")
            .unwrap_err();
        assert!(write_err.contains("failed to write"));

        let _ = fs::remove_dir_all(&dir);
    }
}
