use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::application::ports::AttachmentStore;
use crate::domain::attachment::attachment_folder;

/// Keeps task images under `<root>/<task-id>/`, outside any repository.
pub struct FsAttachmentStore {
    root: PathBuf,
}

impl FsAttachmentStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Resolves a relative `stored_path`, refusing anything that could leave the root.
    fn resolve(&self, stored_path: &str) -> Result<PathBuf, String> {
        let relative = Path::new(stored_path);
        let safe = !stored_path.is_empty()
            && relative
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
        if safe {
            Ok(self.root.join(relative))
        } else {
            Err(format!("'{stored_path}' is not a valid attachment path"))
        }
    }
}

impl AttachmentStore for FsAttachmentStore {
    fn source_size(&self, source_path: &str) -> Result<u64, String> {
        let meta = fs::metadata(source_path).map_err(|e| e.to_string())?;
        if meta.is_file() {
            Ok(meta.len())
        } else {
            Err("not a file".to_string())
        }
    }

    fn read_source(&self, source_path: &str) -> Result<Vec<u8>, String> {
        fs::read(source_path).map_err(|e| e.to_string())
    }

    fn store(&self, source_path: &str, stored_path: &str) -> Result<(), String> {
        let target = self.resolve(stored_path)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(source_path, &target)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn read_stored(&self, stored_path: &str) -> Result<Vec<u8>, String> {
        fs::read(self.resolve(stored_path)?).map_err(|e| e.to_string())
    }

    fn remove(&self, stored_path: &str) -> Result<(), String> {
        match fs::remove_file(self.resolve(stored_path)?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn remove_task(&self, task_id: &str) -> Result<(), String> {
        let Some(folder) = attachment_folder(task_id) else {
            return Ok(());
        };
        match fs::remove_dir_all(self.root.join(folder)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn absolute_path(&self, stored_path: &str) -> String {
        self.root.join(stored_path).display().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("kleiber-attachments-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_reads_and_removes_images_under_the_root() {
        let dir = temp("copy");
        let source = dir.join("shot.png");
        fs::write(&source, [1u8, 2, 3]).unwrap();
        let store = FsAttachmentStore::new(dir.join("attachments"));
        let source_str = source.to_str().unwrap();

        assert_eq!(store.source_size(source_str).unwrap(), 3);
        assert_eq!(store.read_source(source_str).unwrap(), vec![1, 2, 3]);

        store.store(source_str, "t1/01-shot.png").unwrap();
        let stored = dir.join("attachments/t1/01-shot.png");
        assert_eq!(fs::read(&stored).unwrap(), vec![1, 2, 3]);
        assert_eq!(store.read_stored("t1/01-shot.png").unwrap(), vec![1, 2, 3]);
        assert_eq!(
            store.absolute_path("t1/01-shot.png"),
            stored.display().to_string()
        );
        assert!(source.exists(), "the original is copied, never moved");

        store.remove("t1/01-shot.png").unwrap();
        assert!(!stored.exists());
        store.remove("t1/01-shot.png").unwrap();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn removes_a_whole_task_folder_and_tolerates_a_missing_one() {
        let dir = temp("task");
        let source = dir.join("a.png");
        fs::write(&source, [9u8]).unwrap();
        let store = FsAttachmentStore::new(dir.join("attachments"));
        store
            .store(source.to_str().unwrap(), "t1/01-a.png")
            .unwrap();
        store
            .store(source.to_str().unwrap(), "t2/01-a.png")
            .unwrap();

        store.remove_task("t1").unwrap();
        assert!(!dir.join("attachments/t1").exists());
        assert!(dir.join("attachments/t2/01-a.png").exists());
        store.remove_task("t1").unwrap();
        store.remove_task("..").unwrap();
        assert!(dir.join("attachments/t2").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_paths_that_escape_the_root_and_unreadable_sources() {
        let dir = temp("escape");
        let store = FsAttachmentStore::new(dir.join("attachments"));
        for bad in ["", "../x.png", "/etc/passwd", "t1/../../x.png"] {
            assert!(store.store("/nonexistent", bad).is_err(), "{bad}");
            assert!(store.read_stored(bad).is_err());
            assert!(store.remove(bad).is_err());
        }
        assert!(store.source_size("/nonexistent/none.png").is_err());
        assert!(store.read_source("/nonexistent/none.png").is_err());
        assert!(store.source_size(dir.to_str().unwrap()).is_err());
        assert!(store
            .store("/nonexistent/none.png", "t1/01-none.png")
            .is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
