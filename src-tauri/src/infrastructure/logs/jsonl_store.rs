use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use crate::application::ports::SessionLogStore;
use crate::domain::session::SessionLogEntry;

/// Append-only `.jsonl` log store keeping verbose agent streams out of SQLite.
pub struct JsonlSessionLogStore {
    logs_dir: PathBuf,
}

impl JsonlSessionLogStore {
    pub fn new(logs_dir: PathBuf) -> Self {
        Self { logs_dir }
    }

    fn file_path(&self, session_id: &str) -> PathBuf {
        let safe: String = session_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.logs_dir.join(format!("{safe}.jsonl"))
    }
}

impl SessionLogStore for JsonlSessionLogStore {
    fn log_path_for(&self, session_id: &str) -> String {
        self.file_path(session_id).display().to_string()
    }

    fn append(&self, session_id: &str, entry: &SessionLogEntry) -> Result<(), String> {
        fs::create_dir_all(&self.logs_dir)
            .map_err(|e| format!("failed to create logs dir: {e}"))?;
        let path = self.file_path(session_id);
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| format!("failed to open log '{}': {e}", path.display()))?;
        let line = serde_json::to_string(entry).map_err(|e| e.to_string())?;
        writeln!(file, "{line}").map_err(|e| format!("failed to append log: {e}"))
    }

    fn read_recent(
        &self,
        session_id: &str,
        max_entries: usize,
    ) -> Result<Vec<SessionLogEntry>, String> {
        let path = self.file_path(session_id);
        if !path.exists() {
            return Ok(Vec::new());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("failed to read log '{}': {e}", path.display()))?;
        let all: Vec<SessionLogEntry> = content
            .lines()
            .filter_map(|line| serde_json::from_str::<SessionLogEntry>(line).ok())
            .collect();
        let skip = all.len().saturating_sub(max_entries);
        Ok(all.into_iter().skip(skip).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_and_reads_recent_jsonl_entries() {
        let dir = std::env::temp_dir().join(format!("kleiber-jsonl-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = JsonlSessionLogStore::new(dir.clone());

        assert!(store.read_recent("sess-1", 10).unwrap().is_empty());
        assert!(store.log_path_for("sess/1").ends_with("sess_1.jsonl"));

        for i in 0..4 {
            store
                .append(
                    "sess-1",
                    &SessionLogEntry {
                        timestamp_unix: 100 + i,
                        stream: "agent".into(),
                        message: format!("event {i}"),
                    },
                )
                .unwrap();
        }

        let recent = store.read_recent("sess-1", 2).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].message, "event 2");
        assert_eq!(recent[1].message, "event 3");

        let _ = fs::remove_dir_all(&dir);
    }
}
