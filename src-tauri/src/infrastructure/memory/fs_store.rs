use std::fs;
use std::path::{Path, PathBuf};

use crate::application::ports::MemoryStore;
use crate::domain::handoff::{latest_handoff_file, StoredHandoff};
use crate::infrastructure::config::expand_user_path;

/// Filesystem adapter for reading/writing MEMORY.md and exporting kanban.md. Handoffs are local
/// user state kept under `handoffs_dir/<project-id>/`, never inside a project repository.
pub struct FsMemoryStore {
    handoffs_dir: PathBuf,
}

impl FsMemoryStore {
    pub fn new(handoffs_dir: PathBuf) -> Self {
        Self { handoffs_dir }
    }
}

fn newest_handoff_in(dir: &Path, task_id: &str) -> Result<Option<StoredHandoff>, String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(None);
    };
    let names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    let Some(name) = latest_handoff_file(task_id, names.iter().map(String::as_str)) else {
        return Ok(None);
    };
    let path = dir.join(name);
    let markdown = fs::read_to_string(&path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    Ok(Some(StoredHandoff {
        path: path.display().to_string(),
        markdown,
    }))
}

impl MemoryStore for FsMemoryStore {
    fn read_memory(&self, project_path: &str) -> Result<Option<String>, String> {
        let path = expand_user_path(project_path).join("MEMORY.md");
        if !path.exists() {
            return Ok(None);
        }
        fs::read_to_string(&path)
            .map(Some)
            .map_err(|e| format!("failed to read '{}': {e}", path.display()))
    }

    fn save_memory(&self, project_path: &str, content: &str) -> Result<(), String> {
        let base = expand_user_path(project_path);
        fs::create_dir_all(&base)
            .map_err(|e| format!("failed to prepare '{}': {e}", base.display()))?;
        let path = base.join("MEMORY.md");
        fs::write(&path, content).map_err(|e| format!("failed to write '{}': {e}", path.display()))
    }

    fn save_kanban_md(&self, project_path: &str, content: &str) -> Result<String, String> {
        let base = expand_user_path(project_path);
        fs::create_dir_all(&base)
            .map_err(|e| format!("failed to prepare '{}': {e}", base.display()))?;
        let path = base.join("kanban.md");
        fs::write(&path, content)
            .map_err(|e| format!("failed to export '{}': {e}", path.display()))?;
        Ok(path.display().to_string())
    }

    fn save_handoff_md(
        &self,
        project_id: &str,
        filename: &str,
        content: &str,
    ) -> Result<String, String> {
        let dir = self.handoffs_dir.join(project_id);
        fs::create_dir_all(&dir)
            .map_err(|e| format!("failed to prepare '{}': {e}", dir.display()))?;
        let path = dir.join(filename);
        fs::write(&path, content)
            .map_err(|e| format!("failed to write '{}': {e}", path.display()))?;
        Ok(path.display().to_string())
    }

    fn latest_handoff_md(
        &self,
        project_id: &str,
        project_path: &str,
        task_id: &str,
    ) -> Result<Option<StoredHandoff>, String> {
        if let Some(found) = newest_handoff_in(&self.handoffs_dir.join(project_id), task_id)? {
            return Ok(Some(found));
        }
        // Legacy location (before handoffs moved to local user state), read so none is lost.
        let legacy = expand_user_path(project_path).join("docs").join("handoffs");
        newest_handoff_in(&legacy, task_id)
    }

    fn has_agents_md(&self, project_path: &str) -> bool {
        expand_user_path(project_path).join("AGENTS.md").exists()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_saves_memory_and_exports_kanban_on_disk() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-memory-en-fs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let dir_str = dir.to_str().unwrap();

        let store = FsMemoryStore::new(dir.join("state/handoffs"));
        assert!(store.read_memory(dir_str).unwrap().is_none());

        store
            .save_memory(dir_str, "# MEMORY.md\n- Decision 1\n")
            .unwrap();
        assert_eq!(
            store.read_memory(dir_str).unwrap().as_deref(),
            Some("# MEMORY.md\n- Decision 1\n")
        );

        let exported = store
            .save_kanban_md(dir_str, "# Kanban\n- [ ] Test\n")
            .unwrap();
        assert!(exported.ends_with("kanban.md"));
        assert!(dir.join("kanban.md").exists());

        let handoff = store
            .save_handoff_md("p1", "t1-failover-1.md", "# Handoff\n")
            .unwrap();
        assert!(handoff.ends_with("p1/t1-failover-1.md"));
        assert!(dir.join("state/handoffs/p1/t1-failover-1.md").exists());
        assert!(!dir.join("docs").exists());

        assert!(!store.has_agents_md(dir_str));
        fs::write(dir.join("AGENTS.md"), "# Contract\n").unwrap();
        assert!(store.has_agents_md(dir_str));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_the_latest_handoff_and_falls_back_to_legacy_project_files() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-handoff-fs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let project = dir.join("repo");
        let store = FsMemoryStore::new(dir.join("state/handoffs"));
        let project_path = project.to_str().unwrap();

        assert!(store
            .latest_handoff_md("p1", project_path, "t1")
            .unwrap()
            .is_none());

        let legacy_dir = project.join("docs/handoffs");
        fs::create_dir_all(&legacy_dir).unwrap();
        fs::write(legacy_dir.join("t1-failover-50.md"), "LEGACY").unwrap();
        let legacy = store
            .latest_handoff_md("p1", project_path, "t1")
            .unwrap()
            .unwrap();
        assert_eq!(legacy.markdown, "LEGACY");

        store
            .save_handoff_md("p1", "t1-failover-10.md", "OLD")
            .unwrap();
        store
            .save_handoff_md("p1", "t1-failover-20.md", "NEW")
            .unwrap();
        store
            .save_handoff_md("p1", "t2-failover-99.md", "OTHER TASK")
            .unwrap();
        let latest = store
            .latest_handoff_md("p1", project_path, "t1")
            .unwrap()
            .unwrap();
        assert_eq!(latest.markdown, "NEW");
        assert!(latest.path.ends_with("p1/t1-failover-20.md"));
        assert!(store
            .latest_handoff_md("p2", "/nowhere", "t1")
            .unwrap()
            .is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
