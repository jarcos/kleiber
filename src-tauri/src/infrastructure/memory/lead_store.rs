use std::fs;
use std::path::PathBuf;

use crate::application::ports::LeadThreadStore;

/// Local filesystem store for each project's portable `lead-thread.md` under `~/.kleiber/projects/`.
pub struct FsLeadThreadStore {
    root_dir: PathBuf,
}

impl FsLeadThreadStore {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    fn path_for(&self, project_id: &str) -> PathBuf {
        let safe: String = project_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        self.root_dir.join(safe).join("lead-thread.md")
    }
}

impl LeadThreadStore for FsLeadThreadStore {
    fn thread_path_for(&self, project_id: &str) -> String {
        self.path_for(project_id).display().to_string()
    }

    fn read_thread(&self, project_id: &str) -> Result<Option<String>, String> {
        let path = self.path_for(project_id);
        if !path.exists() {
            return Ok(None);
        }
        fs::read_to_string(&path)
            .map(Some)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))
    }

    fn write_thread(&self, project_id: &str, markdown: &str) -> Result<String, String> {
        let path = self.path_for(project_id);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
        fs::write(&path, markdown)
            .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
        Ok(path.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_project_lead_thread_markdown() {
        let dir = std::env::temp_dir().join(format!("kleiber-lead-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = FsLeadThreadStore::new(dir.clone());

        assert_eq!(store.read_thread("pace-load").unwrap(), None);
        let written = store
            .write_thread("pace-load", "# Project Lead Thread\n")
            .unwrap();
        assert!(written.ends_with("pace-load/lead-thread.md"));
        assert_eq!(store.thread_path_for("pace-load"), written);
        assert_eq!(
            store.read_thread("pace-load").unwrap().as_deref(),
            Some("# Project Lead Thread\n")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
