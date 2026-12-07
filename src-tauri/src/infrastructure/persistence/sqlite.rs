use std::fs;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::application::ports::{ProjectRepository, TaskRepository};
use crate::domain::project::{Project, ProjectKind, ProjectPhase};
use crate::domain::routing::TaskComplexity;
use crate::domain::task::{KanbanStatus, NewTaskInput, Task, TaskPriority};

/// SQLite adapter acting as single source of truth for projects and Kanban tasks.
pub struct SqliteRepository {
    conn: Mutex<Connection>,
}

struct RawProjectRow {
    id: String,
    name: String,
    path: String,
    kind: String,
    phase: String,
}

struct RawTaskRow {
    id: String,
    project_id: String,
    external_code: Option<String>,
    title: String,
    description: String,
    status: String,
    priority: String,
    complexity: String,
    verification_command: Option<String>,
    depends_on_json: String,
    blocked_by: Option<String>,
}

const SELECT_TASKS: &str = "SELECT id, project_id, external_code, title, description, status,
            priority, complexity, verification_command, depends_on_json, blocked_by
     FROM tasks";

impl SqliteRepository {
    pub fn open_file(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("failed to create dir: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("failed to open SQLite: {e}"))?;
        Self::initialize(conn)
    }

    pub fn in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("failed to open in-memory SQLite: {e}"))?;
        Self::initialize(conn)
    }

    fn initialize(conn: Connection) -> Result<Self, String> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;

             CREATE TABLE IF NOT EXISTS projects (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 relative_path TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 phase TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS tasks (
                 id TEXT PRIMARY KEY,
                 project_id TEXT NOT NULL,
                 external_code TEXT,
                 title TEXT NOT NULL,
                 description TEXT NOT NULL,
                 status TEXT NOT NULL,
                 priority TEXT NOT NULL,
                 complexity TEXT NOT NULL,
                 verification_command TEXT,
                 depends_on_json TEXT NOT NULL,
                 blocked_by TEXT,
                 FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE
             );",
        )
        .map_err(|e| format!("SQLite schema migration failed: {e}"))?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn encode_enum<T: serde::Serialize>(value: &T) -> Result<String, String> {
        serde_json::to_string(value)
            .map(|s| s.trim_matches('"').to_string())
            .map_err(|e| e.to_string())
    }

    fn decode_enum<T: serde::de::DeserializeOwned>(raw: &str) -> Result<T, String> {
        serde_json::from_str(&format!("\"{raw}\"")).map_err(|e| e.to_string())
    }

    fn read_project_row(row: &Row<'_>) -> rusqlite::Result<RawProjectRow> {
        Ok(RawProjectRow {
            id: row.get(0)?,
            name: row.get(1)?,
            path: row.get(2)?,
            kind: row.get(3)?,
            phase: row.get(4)?,
        })
    }

    fn to_project(raw: RawProjectRow) -> Result<Project, String> {
        let kind: ProjectKind = Self::decode_enum(&raw.kind)?;
        let phase: ProjectPhase = Self::decode_enum(&raw.phase)?;
        Project::new(raw.id, raw.name, raw.path, kind, phase).map_err(|e| e.to_string())
    }

    fn read_task_row(row: &Row<'_>) -> rusqlite::Result<RawTaskRow> {
        Ok(RawTaskRow {
            id: row.get(0)?,
            project_id: row.get(1)?,
            external_code: row.get(2)?,
            title: row.get(3)?,
            description: row.get(4)?,
            status: row.get(5)?,
            priority: row.get(6)?,
            complexity: row.get(7)?,
            verification_command: row.get(8)?,
            depends_on_json: row.get(9)?,
            blocked_by: row.get(10)?,
        })
    }

    fn to_task(raw: RawTaskRow) -> Result<Task, String> {
        let status: KanbanStatus = Self::decode_enum(&raw.status)?;
        let priority: TaskPriority = Self::decode_enum(&raw.priority)?;
        let complexity: TaskComplexity = Self::decode_enum(&raw.complexity)?;
        let depends_on: Vec<String> =
            serde_json::from_str(&raw.depends_on_json).map_err(|e| e.to_string())?;

        Task::new(NewTaskInput {
            id: raw.id,
            project_id: raw.project_id,
            external_code: raw.external_code,
            title: raw.title,
            description: raw.description,
            status,
            priority,
            complexity,
            verification_command: raw.verification_command,
            depends_on,
            blocked_by: raw.blocked_by,
        })
        .map_err(|e| e.to_string())
    }
}

impl ProjectRepository for SqliteRepository {
    fn list(&self) -> Result<Vec<Project>, String> {
        let conn = self.conn.lock().unwrap();
        let rows: Vec<RawProjectRow> = conn
            .prepare("SELECT id, name, relative_path, kind, phase FROM projects")
            .and_then(|mut s| s.query_map([], Self::read_project_row)?.collect())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(Self::to_project).collect()
    }

    fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .prepare("SELECT id, name, relative_path, kind, phase FROM projects WHERE id = ?1")
            .and_then(|mut s| s.query_row([id], Self::read_project_row).optional())
            .map_err(|e| e.to_string())?;
        row.map(Self::to_project).transpose()
    }

    fn save(&self, project: &Project) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let kind = Self::encode_enum(&project.kind())?;
        let phase = Self::encode_enum(&project.phase())?;
        conn.execute(
            "INSERT INTO projects (id, name, relative_path, kind, phase)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               relative_path = excluded.relative_path,
               kind = excluded.kind,
               phase = excluded.phase",
            params![
                project.id(),
                project.name(),
                project.relative_path(),
                kind,
                phase
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

impl TaskRepository for SqliteRepository {
    fn list_all(&self) -> Result<Vec<Task>, String> {
        let conn = self.conn.lock().unwrap();
        let rows: Vec<RawTaskRow> = conn
            .prepare(SELECT_TASKS)
            .and_then(|mut s| s.query_map([], Self::read_task_row)?.collect())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(Self::to_task).collect()
    }

    fn list_by_project(&self, project_id: &str) -> Result<Vec<Task>, String> {
        let conn = self.conn.lock().unwrap();
        let query = format!("{SELECT_TASKS} WHERE project_id = ?1");
        let rows: Vec<RawTaskRow> = conn
            .prepare(&query)
            .and_then(|mut s| s.query_map([project_id], Self::read_task_row)?.collect())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(Self::to_task).collect()
    }

    fn find_by_id(&self, id: &str) -> Result<Option<Task>, String> {
        let conn = self.conn.lock().unwrap();
        let query = format!("{SELECT_TASKS} WHERE id = ?1");
        let row = conn
            .prepare(&query)
            .and_then(|mut s| s.query_row([id], Self::read_task_row).optional())
            .map_err(|e| e.to_string())?;
        row.map(Self::to_task).transpose()
    }

    fn save(&self, task: &Task) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let status = Self::encode_enum(&task.status())?;
        let priority = Self::encode_enum(&task.priority())?;
        let complexity = Self::encode_enum(&task.complexity())?;
        let depends_json = serde_json::to_string(task.depends_on()).map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO tasks (
                 id, project_id, external_code, title, description, status,
                 priority, complexity, verification_command, depends_on_json, blocked_by
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET
                 project_id = excluded.project_id,
                 external_code = excluded.external_code,
                 title = excluded.title,
                 description = excluded.description,
                 status = excluded.status,
                 priority = excluded.priority,
                 complexity = excluded.complexity,
                 verification_command = excluded.verification_command,
                 depends_on_json = excluded.depends_on_json,
                 blocked_by = excluded.blocked_by",
            params![
                task.id(),
                task.project_id(),
                task.external_code(),
                task.title(),
                task.description(),
                status,
                priority,
                complexity,
                task.verification_command(),
                depends_json,
                task.blocked_by(),
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_and_loads_projects_and_tasks_in_sqlite() {
        let repo = SqliteRepository::in_memory().unwrap();
        let project = Project::new(
            "demo-proj",
            "SQLite Demo",
            "~/Projects/demo",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();

        ProjectRepository::save(&repo, &project).unwrap();
        assert_eq!(ProjectRepository::list(&repo).unwrap().len(), 1);
        assert_eq!(
            ProjectRepository::find_by_id(&repo, "demo-proj")
                .unwrap()
                .unwrap()
                .name(),
            "SQLite Demo"
        );
        assert!(ProjectRepository::find_by_id(&repo, "missing")
            .unwrap()
            .is_none());

        let task = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "demo-proj".into(),
            external_code: Some("k10".into()),
            title: "Verify SQLite".into(),
            description: "Roundtrip test".into(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: Some("sh .puerta".into()),
            depends_on: vec!["k9".into()],
            blocked_by: None,
        })
        .unwrap();

        TaskRepository::save(&repo, &task).unwrap();
        assert_eq!(TaskRepository::list_all(&repo).unwrap().len(), 1);
        assert_eq!(
            TaskRepository::list_by_project(&repo, "demo-proj")
                .unwrap()
                .len(),
            1
        );
        let loaded = TaskRepository::find_by_id(&repo, "t1").unwrap().unwrap();
        assert_eq!(loaded.external_code(), Some("k10"));
        assert_eq!(loaded.depends_on(), &["k9"]);
        assert!(TaskRepository::find_by_id(&repo, "other")
            .unwrap()
            .is_none());
    }

    #[test]
    fn opens_file_backed_sqlite_database() {
        let path = std::env::temp_dir()
            .join("kleiber-sqlite-en-test")
            .join("test.db");
        let _ = fs::remove_file(&path);
        let repo = SqliteRepository::open_file(&path).unwrap();
        assert!(ProjectRepository::list(&repo).unwrap().is_empty());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
