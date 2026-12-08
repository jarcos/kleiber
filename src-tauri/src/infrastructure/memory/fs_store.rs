use std::fs;

use crate::application::ports::MemoryStore;
use crate::infrastructure::config::expand_user_path;

/// Filesystem adapter for reading/writing MEMORY.md and exporting kanban.md.
pub struct FsMemoryStore;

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
        project_path: &str,
        filename: &str,
        content: &str,
    ) -> Result<String, String> {
        let dir = expand_user_path(project_path).join("docs").join("handoffs");
        fs::create_dir_all(&dir)
            .map_err(|e| format!("failed to prepare '{}': {e}", dir.display()))?;
        let path = dir.join(filename);
        fs::write(&path, content)
            .map_err(|e| format!("failed to write '{}': {e}", path.display()))?;
        Ok(path.display().to_string())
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

        let store = FsMemoryStore;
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
            .save_handoff_md(dir_str, "t1-failover.md", "# Handoff\n")
            .unwrap();
        assert!(handoff.ends_with("t1-failover.md"));
        assert!(dir.join("docs/handoffs/t1-failover.md").exists());

        assert!(!store.has_agents_md(dir_str));
        fs::write(dir.join("AGENTS.md"), "# Contract\n").unwrap();
        assert!(store.has_agents_md(dir_str));

        let _ = fs::remove_dir_all(&dir);
    }
}
