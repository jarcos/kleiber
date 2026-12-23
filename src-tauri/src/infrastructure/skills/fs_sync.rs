use std::fs;

use crate::application::ports::SkillSyncStore;
use crate::infrastructure::memory::fs_store::existing_workspace;

/// Filesystem adapter syncing Kleiber's portable `SKILL.md` files into a workspace.
pub struct FsSkillSyncStore;

impl SkillSyncStore for FsSkillSyncStore {
    fn write_skill_file(
        &self,
        project_path: &str,
        relative_path: &str,
        content: &str,
    ) -> Result<String, String> {
        let target = existing_workspace(project_path)?.join(relative_path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to prepare '{}': {e}", parent.display()))?;
        }
        fs::write(&target, content)
            .map_err(|e| format!("failed to write '{}': {e}", target.display()))?;
        Ok(target.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_portable_skill_files_creating_parent_directories() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-skills-fs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = FsSkillSyncStore;
        assert!(store
            .write_skill_file(dir.to_str().unwrap(), "SKILL.md", "x")
            .is_err());
        assert!(!dir.exists());
        fs::create_dir_all(&dir).unwrap();

        let path = store
            .write_skill_file(
                dir.to_str().unwrap(),
                ".claude/skills/kleiber-verify/SKILL.md",
                "---\nname: kleiber-verify\n---\n",
            )
            .unwrap();
        assert!(path.ends_with("SKILL.md"));
        assert!(dir.join(".claude/skills/kleiber-verify/SKILL.md").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
