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

    fn read_conventions(&self, project_path: &str) -> Result<Option<String>, String> {
        let path = expand_user_path(project_path).join("KLEIBER.md");
        match fs::read_to_string(&path) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("failed to read '{}': {error}", path.display())),
        }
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

    use crate::application::conventions::{refresh_projects, RefreshStatus};
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};

    #[test]
    fn previews_and_refreshes_only_selected_outdated_projects() {
        let root =
            std::env::temp_dir().join(format!("kleiber-refresh-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let template = "Conventions version: **2**\n<!-- kleiber:profile:start -->\nplaceholder\n<!-- kleiber:profile:end -->\nnew";
        let old = "Conventions version: **1**\n<!-- kleiber:profile:start -->\n- **Workflow**: external\ncustom\n<!-- kleiber:profile:end -->\nold";
        let current = template.replace("placeholder", "custom");
        let newer = current.replace("**2**", "**3**");
        let trunk = old.replace("external", "trunk");
        let files = [
            Some(old),
            Some(&current),
            Some("manual"),
            None,
            Some(&newer),
            Some(&trunk),
            Some(old),
        ];
        let projects: Vec<_> = files
            .iter()
            .enumerate()
            .map(|(i, file)| {
                let path = root.join(i.to_string());
                fs::create_dir_all(&path).unwrap();
                if i == 0 {
                    fs::create_dir_all(path.join(".git")).unwrap();
                }
                if let Some(content) = file {
                    fs::write(path.join("KLEIBER.md"), content).unwrap();
                }
                Project::new(
                    i.to_string(),
                    format!("Project {i}"),
                    path.to_str().unwrap(),
                    ProjectKind::GitRepository,
                    ProjectPhase::Active,
                )
                .unwrap()
            })
            .collect();
        let store = FsConventionsStore;
        let preview = refresh_projects(&projects, &store, template, None);
        assert_eq!(
            preview.iter().map(|p| p.status).collect::<Vec<_>>(),
            vec![
                RefreshStatus::Outdated,
                RefreshStatus::Unchanged,
                RefreshStatus::Skipped,
                RefreshStatus::Skipped,
                RefreshStatus::Unchanged,
                RefreshStatus::Outdated,
                RefreshStatus::Outdated
            ]
        );
        assert!(!root.join("0/.git/info/exclude").exists());
        assert_eq!(fs::read_to_string(root.join("0/KLEIBER.md")).unwrap(), old);
        let edited = old.replace("custom", "edited after preview");
        fs::write(root.join("0/KLEIBER.md"), &edited).unwrap();
        let result = refresh_projects(&projects, &store, template, Some(&["0".into(), "6".into()]));
        assert_eq!(
            result.iter().map(|p| p.status).collect::<Vec<_>>(),
            vec![RefreshStatus::Refreshed, RefreshStatus::Error]
        );
        assert_eq!(
            fs::read_to_string(root.join("0/KLEIBER.md")).unwrap(),
            edited.replace("**1**", "**2**").replace("\nold", "\nnew")
        );
        assert_eq!(
            fs::read_to_string(root.join("0/.git/info/exclude")).unwrap(),
            "KLEIBER.md\n"
        );
        for (i, file) in files.iter().enumerate().skip(1) {
            assert_eq!(
                fs::read_to_string(root.join(format!("{i}/KLEIBER.md")))
                    .ok()
                    .as_deref(),
                *file
            );
        }
        let remaining =
            refresh_projects(&projects, &store, template, Some(&["0".into(), "5".into()]));
        assert_eq!(
            remaining.iter().map(|p| p.status).collect::<Vec<_>>(),
            vec![RefreshStatus::Unchanged, RefreshStatus::Refreshed]
        );
        assert_eq!(
            fs::read_to_string(root.join("0/.git/info/exclude")).unwrap(),
            "KLEIBER.md\n"
        );
        assert!(!root.join("5/.git/info/exclude").exists());
        fs::remove_dir_all(root).unwrap();
    }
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
