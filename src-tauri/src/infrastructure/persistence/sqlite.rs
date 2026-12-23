use std::fs;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::application::ports::{
    GodModeSettingsRepository, InputRequestRepository, ProjectRepository, QuotaRepository,
    SessionRepository, TaskDeleter, TaskOrderRepository, TaskRepository, TelemetryRepository,
};
use crate::domain::attachment::TaskAttachment;
use crate::domain::god_mode::{InputRequest, NeedsInputKind};
use crate::domain::project::{Project, ProjectKind, ProjectPhase};
use crate::domain::quota::QuotaState;
use crate::domain::routing::{ModelEffort, ProviderKind, TaskComplexity};
use crate::domain::session::{ExecutionMode, SessionRecord, SessionStatus};
use crate::domain::task::{KanbanStatus, NewTaskInput, Task, TaskCompletion, TaskPriority};
use crate::domain::task_order::{assign_positions, next_position};
use crate::domain::telemetry::{
    ImprovementProposal, ProposalKind, ProposalStatus, TelemetryRecord,
};

/// SQLite adapter acting as single source of truth for projects, tasks, and session metadata.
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
    completion: Option<String>,
}

struct RawSessionRow {
    id: String,
    project_id: String,
    task_id: String,
    provider_id: String,
    provider_name: String,
    provider_kind: String,
    model: String,
    effort: String,
    mode: String,
    status: String,
    allowed_mcps_json: String,
    estimated_mcp_tokens_saved: u32,
    rtk_enabled: bool,
    log_path: String,
    tmux_session: Option<String>,
    command_preview: String,
    started_at_unix: u64,
    finished_at_unix: Option<u64>,
    exit_code: Option<i32>,
    output_summary: String,
    worktree_path: Option<String>,
}

const SELECT_TASKS: &str = "SELECT id, project_id, external_code, title, description, status,
            priority, complexity, verification_command, depends_on_json, blocked_by,
            completion
     FROM tasks";

const SELECT_SESSIONS: &str =
    "SELECT id, project_id, task_id, provider_id, provider_name, provider_kind, model,
            effort, mode, status, allowed_mcps_json, estimated_mcp_tokens_saved, rtk_enabled,
            log_path, tmux_session, command_preview, started_at_unix, finished_at_unix,
            exit_code, output_summary, worktree_path
     FROM sessions";

const SELECT_INPUT_REQUESTS: &str =
    "SELECT id, task_id, project_id, kind, reason, question, answer, created_at_unix,
            answered_at_unix
     FROM input_requests";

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
             );

             CREATE TABLE IF NOT EXISTS task_attachments (
                 task_id TEXT NOT NULL,
                 position INTEGER NOT NULL,
                 file_name TEXT NOT NULL,
                 mime_type TEXT NOT NULL,
                 size_bytes INTEGER NOT NULL,
                 stored_path TEXT NOT NULL,
                 PRIMARY KEY (task_id, stored_path),
                 FOREIGN KEY(task_id) REFERENCES tasks(id) ON DELETE CASCADE
             );

             CREATE TABLE IF NOT EXISTS sessions (
                 id TEXT PRIMARY KEY,
                 project_id TEXT NOT NULL,
                 task_id TEXT NOT NULL,
                 provider_id TEXT NOT NULL,
                 provider_name TEXT NOT NULL,
                 provider_kind TEXT NOT NULL,
                 model TEXT NOT NULL,
                 effort TEXT NOT NULL,
                 mode TEXT NOT NULL,
                 status TEXT NOT NULL,
                 allowed_mcps_json TEXT NOT NULL,
                 estimated_mcp_tokens_saved INTEGER NOT NULL,
                 rtk_enabled INTEGER NOT NULL,
                 log_path TEXT NOT NULL,
                 tmux_session TEXT,
                 command_preview TEXT NOT NULL,
                 started_at_unix INTEGER NOT NULL,
                 finished_at_unix INTEGER,
                 exit_code INTEGER,
                 output_summary TEXT NOT NULL,
                 FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE,
                 FOREIGN KEY(task_id) REFERENCES tasks(id) ON DELETE CASCADE
             );

             CREATE TABLE IF NOT EXISTS provider_quotas (
                 provider_id TEXT PRIMARY KEY,
                 available_pct INTEGER NOT NULL,
                 window_5h_pct INTEGER NOT NULL DEFAULT 100,
                 window_5h_reset_unix INTEGER NOT NULL DEFAULT 0,
                 weekly_pct INTEGER NOT NULL DEFAULT 100,
                 weekly_reset_unix INTEGER NOT NULL DEFAULT 0,
                 sessions_launched INTEGER NOT NULL,
                 rate_limit_hits INTEGER NOT NULL,
                 last_updated_unix INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS telemetry_records (
                 id TEXT PRIMARY KEY,
                 project_id TEXT NOT NULL,
                 task_id TEXT NOT NULL,
                 provider_id TEXT NOT NULL,
                 provider_name TEXT NOT NULL,
                 model TEXT NOT NULL,
                 complexity TEXT NOT NULL,
                 gate_passed_first_try INTEGER NOT NULL,
                 estimated_mcp_tokens_saved INTEGER NOT NULL,
                 rtk_enabled INTEGER NOT NULL,
                 duration_secs INTEGER NOT NULL,
                 failure_reason TEXT,
                 recorded_at_unix INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS improvement_proposals (
                 id TEXT PRIMARY KEY,
                 project_id TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 title TEXT NOT NULL,
                 rationale TEXT NOT NULL,
                 suggested_change TEXT NOT NULL,
                 status TEXT NOT NULL,
                 created_at_unix INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS god_mode_project_settings (
                 project_id TEXT PRIMARY KEY,
                 excluded INTEGER NOT NULL DEFAULT 0
             );

             CREATE TABLE IF NOT EXISTS input_requests (
                 id TEXT PRIMARY KEY,
                 task_id TEXT NOT NULL,
                 project_id TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 reason TEXT NOT NULL,
                 question TEXT NOT NULL,
                 answer TEXT,
                 created_at_unix INTEGER NOT NULL,
                 answered_at_unix INTEGER
             );",
        )
        .map_err(|e| format!("SQLite schema migration failed: {e}"))?;

        for migration in [
            "ALTER TABLE provider_quotas ADD COLUMN window_5h_pct INTEGER NOT NULL DEFAULT 100",
            "ALTER TABLE provider_quotas ADD COLUMN window_5h_reset_unix INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE provider_quotas ADD COLUMN weekly_pct INTEGER NOT NULL DEFAULT 100",
            "ALTER TABLE provider_quotas ADD COLUMN weekly_reset_unix INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE sessions ADD COLUMN worktree_path TEXT",
            "ALTER TABLE telemetry_records ADD COLUMN gate_ran INTEGER NOT NULL DEFAULT 1",
        ] {
            let _ = conn.execute(migration, []);
        }

        // How finished tasks were verified. The first time, it is recovered from what each task's
        // sessions recorded; tasks without such a record stay unknown.
        if conn
            .execute("ALTER TABLE tasks ADD COLUMN completion TEXT", [])
            .is_ok()
        {
            for (summary, completion) in [
                ("Task closed (no gate configured)%", "no_gate"),
                ("Verification gate passed%", "gate_passed"),
            ] {
                conn.execute(
                    "UPDATE tasks SET completion = ?2 WHERE status = 'done' AND EXISTS (
                         SELECT 1 FROM sessions
                         WHERE sessions.task_id = tasks.id AND sessions.output_summary LIKE ?1
                     )",
                    [summary, completion],
                )
                .map_err(|e| format!("SQLite task completion backfill failed: {e}"))?;
            }
        }

        // Manual task order. Existing rows get their current display order (per project, by
        // insertion) exactly once: the backfill only runs when the column was just added.
        if conn
            .execute(
                "ALTER TABLE tasks ADD COLUMN position INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .is_ok()
        {
            conn.execute(
                "UPDATE tasks SET position = (
                     SELECT COUNT(*) FROM tasks other
                     WHERE other.project_id = tasks.project_id AND other.rowid < tasks.rowid
                 )",
                [],
            )
            .map_err(|e| format!("SQLite task order backfill failed: {e}"))?;
        }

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
            completion: row.get(11)?,
        })
    }

    fn load_attachments(conn: &Connection, task_id: &str) -> Result<Vec<TaskAttachment>, String> {
        conn.prepare(
            "SELECT file_name, mime_type, size_bytes, stored_path
             FROM task_attachments WHERE task_id = ?1 ORDER BY position",
        )
        .and_then(|mut s| {
            s.query_map([task_id], |row| {
                Ok(TaskAttachment {
                    file_name: row.get(0)?,
                    mime_type: row.get(1)?,
                    size_bytes: row.get::<_, i64>(2)? as u64,
                    stored_path: row.get(3)?,
                })
            })?
            .collect()
        })
        .map_err(|e| e.to_string())
    }

    fn to_task(conn: &Connection, raw: RawTaskRow) -> Result<Task, String> {
        let mut task = Self::build_task(raw)?;
        let attachments = Self::load_attachments(conn, task.id())?;
        task.attach(attachments);
        Ok(task)
    }

    fn build_task(raw: RawTaskRow) -> Result<Task, String> {
        let status: KanbanStatus = Self::decode_enum(&raw.status)?;
        let priority: TaskPriority = Self::decode_enum(&raw.priority)?;
        let complexity: TaskComplexity = Self::decode_enum(&raw.complexity)?;
        let mut depends_on: Vec<String> =
            serde_json::from_str(&raw.depends_on_json).map_err(|e| e.to_string())?;
        // Older versions could import a task that depended on itself and could never be closed.
        depends_on.retain(|dep| *dep != raw.id && Some(dep) != raw.external_code.as_ref());

        let completion: Option<TaskCompletion> = raw
            .completion
            .as_deref()
            .map(Self::decode_enum)
            .transpose()?;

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
        .map(|task| task.with_completion(completion))
        .map_err(|e| e.to_string())
    }

    fn read_session_row(row: &Row<'_>) -> rusqlite::Result<RawSessionRow> {
        Ok(RawSessionRow {
            id: row.get(0)?,
            project_id: row.get(1)?,
            task_id: row.get(2)?,
            provider_id: row.get(3)?,
            provider_name: row.get(4)?,
            provider_kind: row.get(5)?,
            model: row.get(6)?,
            effort: row.get(7)?,
            mode: row.get(8)?,
            status: row.get(9)?,
            allowed_mcps_json: row.get(10)?,
            estimated_mcp_tokens_saved: row.get(11)?,
            rtk_enabled: row.get::<_, i64>(12)? != 0,
            log_path: row.get(13)?,
            tmux_session: row.get(14)?,
            command_preview: row.get(15)?,
            started_at_unix: row.get(16)?,
            finished_at_unix: row.get(17)?,
            exit_code: row.get(18)?,
            output_summary: row.get(19)?,
            worktree_path: row.get(20)?,
        })
    }

    fn to_session(raw: RawSessionRow) -> Result<SessionRecord, String> {
        let provider_kind: ProviderKind = Self::decode_enum(&raw.provider_kind)?;
        let effort: ModelEffort = Self::decode_enum(&raw.effort)?;
        let mode: ExecutionMode = Self::decode_enum(&raw.mode)?;
        let status: SessionStatus = Self::decode_enum(&raw.status)?;
        let allowed_mcps: Vec<String> =
            serde_json::from_str(&raw.allowed_mcps_json).map_err(|e| e.to_string())?;
        Ok(SessionRecord {
            id: raw.id,
            project_id: raw.project_id,
            task_id: raw.task_id,
            provider_id: raw.provider_id,
            provider_name: raw.provider_name,
            provider_kind,
            model: raw.model,
            effort,
            mode,
            status,
            allowed_mcps,
            estimated_mcp_tokens_saved: raw.estimated_mcp_tokens_saved,
            rtk_enabled: raw.rtk_enabled,
            log_path: raw.log_path,
            tmux_session: raw.tmux_session,
            command_preview: raw.command_preview,
            started_at_unix: raw.started_at_unix,
            finished_at_unix: raw.finished_at_unix,
            exit_code: raw.exit_code,
            output_summary: raw.output_summary,
            worktree_path: raw.worktree_path,
        })
    }

    fn read_quota_row(row: &Row<'_>) -> rusqlite::Result<QuotaState> {
        Ok(QuotaState {
            provider_id: row.get(0)?,
            available_pct: row.get(1)?,
            window_5h_pct: row.get(2)?,
            window_5h_reset_unix: row.get(3)?,
            weekly_pct: row.get(4)?,
            weekly_reset_unix: row.get(5)?,
            sessions_launched: row.get(6)?,
            rate_limit_hits: row.get(7)?,
            last_updated_unix: row.get(8)?,
        })
    }

    fn read_telemetry_row(row: &Row<'_>) -> rusqlite::Result<(TelemetryRecord, String)> {
        Ok((
            TelemetryRecord {
                id: row.get(0)?,
                project_id: row.get(1)?,
                task_id: row.get(2)?,
                provider_id: row.get(3)?,
                provider_name: row.get(4)?,
                model: row.get(5)?,
                complexity: TaskComplexity::Standard,
                gate_passed_first_try: row.get::<_, i64>(7)? != 0,
                estimated_mcp_tokens_saved: row.get(8)?,
                rtk_enabled: row.get::<_, i64>(9)? != 0,
                duration_secs: row.get(10)?,
                failure_reason: row.get(11)?,
                recorded_at_unix: row.get(12)?,
                gate_ran: row.get::<_, i64>(13)? != 0,
            },
            row.get(6)?,
        ))
    }

    fn to_telemetry(
        (mut rec, complexity_raw): (TelemetryRecord, String),
    ) -> Result<TelemetryRecord, String> {
        rec.complexity = Self::decode_enum(&complexity_raw)?;
        Ok(rec)
    }

    fn read_proposal_row(row: &Row<'_>) -> rusqlite::Result<(ImprovementProposal, String, String)> {
        Ok((
            ImprovementProposal {
                id: row.get(0)?,
                project_id: row.get(1)?,
                kind: ProposalKind::EscalateTier,
                title: row.get(3)?,
                rationale: row.get(4)?,
                suggested_change: row.get(5)?,
                status: ProposalStatus::Pending,
                created_at_unix: row.get(7)?,
            },
            row.get(2)?,
            row.get(6)?,
        ))
    }

    fn to_proposal(
        (mut prop, kind_raw, status_raw): (ImprovementProposal, String, String),
    ) -> Result<ImprovementProposal, String> {
        prop.kind = Self::decode_enum(&kind_raw)?;
        prop.status = Self::decode_enum(&status_raw)?;
        Ok(prop)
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
            .prepare(&format!("{SELECT_TASKS} ORDER BY position, rowid"))
            .and_then(|mut s| s.query_map([], Self::read_task_row)?.collect())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(|r| Self::to_task(&conn, r)).collect()
    }

    fn list_by_project(&self, project_id: &str) -> Result<Vec<Task>, String> {
        let conn = self.conn.lock().unwrap();
        let query = format!("{SELECT_TASKS} WHERE project_id = ?1 ORDER BY position, rowid");
        let rows: Vec<RawTaskRow> = conn
            .prepare(&query)
            .and_then(|mut s| s.query_map([project_id], Self::read_task_row)?.collect())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(|r| Self::to_task(&conn, r)).collect()
    }

    fn list_all_by_age(&self) -> Result<Vec<Task>, String> {
        let conn = self.conn.lock().unwrap();
        let rows: Vec<RawTaskRow> = conn
            .prepare(&format!("{SELECT_TASKS} ORDER BY rowid"))
            .and_then(|mut s| s.query_map([], Self::read_task_row)?.collect())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(|r| Self::to_task(&conn, r)).collect()
    }

    fn find_by_id(&self, id: &str) -> Result<Option<Task>, String> {
        let conn = self.conn.lock().unwrap();
        let query = format!("{SELECT_TASKS} WHERE id = ?1");
        let row = conn
            .prepare(&query)
            .and_then(|mut s| s.query_row([id], Self::read_task_row).optional())
            .map_err(|e| e.to_string())?;
        row.map(|r| Self::to_task(&conn, r)).transpose()
    }

    fn save(&self, task: &Task) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let status = Self::encode_enum(&task.status())?;
        let priority = Self::encode_enum(&task.priority())?;
        let complexity = Self::encode_enum(&task.complexity())?;
        let depends_json = serde_json::to_string(task.depends_on()).map_err(|e| e.to_string())?;
        let completion = task
            .completion()
            .as_ref()
            .map(Self::encode_enum)
            .transpose()?;

        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        // A brand-new task goes to the end of its project; an update keeps its place.
        let max_position: Option<i64> = tx
            .query_row(
                "SELECT MAX(position) FROM tasks WHERE project_id = ?1",
                [task.project_id()],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO tasks (
                 id, project_id, external_code, title, description, status,
                 priority, complexity, verification_command, depends_on_json, blocked_by,
                 position, completion
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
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
                 blocked_by = excluded.blocked_by,
                 completion = excluded.completion",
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
                next_position(max_position),
                completion,
            ],
        )
        .map_err(|e| e.to_string())?;

        tx.execute(
            "DELETE FROM task_attachments WHERE task_id = ?1",
            [task.id()],
        )
        .map_err(|e| e.to_string())?;
        for (position, attachment) in task.attachments().iter().enumerate() {
            tx.execute(
                "INSERT INTO task_attachments
                     (task_id, position, file_name, mime_type, size_bytes, stored_path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    task.id(),
                    position as i64,
                    attachment.file_name,
                    attachment.mime_type,
                    attachment.size_bytes as i64,
                    attachment.stored_path,
                ],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }
}

impl TaskOrderRepository for SqliteRepository {
    fn reorder(&self, project_id: &str, ordered_ids: &[String]) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

        let mut positions = Vec::with_capacity(ordered_ids.len());
        for id in ordered_ids {
            let owned: Option<(String, i64)> = tx
                .query_row(
                    "SELECT project_id, position FROM tasks WHERE id = ?1",
                    [id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            match owned {
                Some((owner, position)) if owner == project_id => positions.push(position),
                Some(_) => return Err(format!("task '{id}' does not belong to '{project_id}'")),
                None => return Err(format!("task '{id}' does not exist")),
            }
        }
        let distinct: std::collections::HashSet<&String> = ordered_ids.iter().collect();
        if distinct.len() != ordered_ids.len() {
            return Err("a task appears twice in the new order".to_string());
        }

        for (id, position) in assign_positions(&positions, ordered_ids) {
            tx.execute(
                "UPDATE tasks SET position = ?1 WHERE id = ?2",
                params![position, id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }
}

impl TaskDeleter for SqliteRepository {
    fn delete(&self, task_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM tasks WHERE id = ?1", [task_id])
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

impl SessionRepository for SqliteRepository {
    fn list(&self, project_id: Option<&str>) -> Result<Vec<SessionRecord>, String> {
        let conn = self.conn.lock().unwrap();
        let rows: Vec<RawSessionRow> = match project_id {
            Some(pid) => conn
                .prepare(&format!("{SELECT_SESSIONS} WHERE project_id = ?1"))
                .and_then(|mut s| s.query_map([pid], Self::read_session_row)?.collect())
                .map_err(|e| e.to_string())?,
            None => conn
                .prepare(SELECT_SESSIONS)
                .and_then(|mut s| s.query_map([], Self::read_session_row)?.collect())
                .map_err(|e| e.to_string())?,
        };
        rows.into_iter().map(Self::to_session).collect()
    }

    fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String> {
        let conn = self.conn.lock().unwrap();
        let query = format!("{SELECT_SESSIONS} WHERE id = ?1");
        let row = conn
            .prepare(&query)
            .and_then(|mut s| s.query_row([id], Self::read_session_row).optional())
            .map_err(|e| e.to_string())?;
        row.map(Self::to_session).transpose()
    }

    fn save(&self, record: &SessionRecord) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let provider_kind = Self::encode_enum(&record.provider_kind)?;
        let effort = Self::encode_enum(&record.effort)?;
        let mode = Self::encode_enum(&record.mode)?;
        let status = Self::encode_enum(&record.status)?;
        let mcps_json = serde_json::to_string(&record.allowed_mcps).map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO sessions (
                 id, project_id, task_id, provider_id, provider_name, provider_kind, model,
                 effort, mode, status, allowed_mcps_json, estimated_mcp_tokens_saved, rtk_enabled,
                 log_path, tmux_session, command_preview, started_at_unix, finished_at_unix,
                 exit_code, output_summary, worktree_path
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
             ON CONFLICT(id) DO UPDATE SET
                 status = excluded.status,
                 worktree_path = excluded.worktree_path,
                 tmux_session = excluded.tmux_session,
                 finished_at_unix = excluded.finished_at_unix,
                 exit_code = excluded.exit_code,
                 output_summary = excluded.output_summary",
            params![
                record.id,
                record.project_id,
                record.task_id,
                record.provider_id,
                record.provider_name,
                provider_kind,
                record.model,
                effort,
                mode,
                status,
                mcps_json,
                record.estimated_mcp_tokens_saved,
                i64::from(record.rtk_enabled),
                record.log_path,
                record.tmux_session,
                record.command_preview,
                record.started_at_unix,
                record.finished_at_unix,
                record.exit_code,
                record.output_summary,
                record.worktree_path,
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

impl QuotaRepository for SqliteRepository {
    fn list(&self) -> Result<Vec<QuotaState>, String> {
        let conn = self.conn.lock().unwrap();
        conn.prepare(
            "SELECT provider_id, available_pct, window_5h_pct, window_5h_reset_unix,
                    weekly_pct, weekly_reset_unix, sessions_launched, rate_limit_hits,
                    last_updated_unix
             FROM provider_quotas",
        )
        .and_then(|mut s| s.query_map([], Self::read_quota_row)?.collect())
        .map_err(|e| e.to_string())
    }

    fn find_by_provider(&self, provider_id: &str) -> Result<Option<QuotaState>, String> {
        let conn = self.conn.lock().unwrap();
        conn.prepare(
            "SELECT provider_id, available_pct, window_5h_pct, window_5h_reset_unix,
                    weekly_pct, weekly_reset_unix, sessions_launched, rate_limit_hits,
                    last_updated_unix
             FROM provider_quotas WHERE provider_id = ?1",
        )
        .and_then(|mut s| s.query_row([provider_id], Self::read_quota_row).optional())
        .map_err(|e| e.to_string())
    }

    fn save(&self, state: &QuotaState) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO provider_quotas (
                 provider_id, available_pct, window_5h_pct, window_5h_reset_unix,
                 weekly_pct, weekly_reset_unix, sessions_launched, rate_limit_hits,
                 last_updated_unix
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(provider_id) DO UPDATE SET
                 available_pct = excluded.available_pct,
                 window_5h_pct = excluded.window_5h_pct,
                 window_5h_reset_unix = excluded.window_5h_reset_unix,
                 weekly_pct = excluded.weekly_pct,
                 weekly_reset_unix = excluded.weekly_reset_unix,
                 sessions_launched = excluded.sessions_launched,
                 rate_limit_hits = excluded.rate_limit_hits,
                 last_updated_unix = excluded.last_updated_unix",
            params![
                state.provider_id,
                state.available_pct,
                state.window_5h_pct,
                state.window_5h_reset_unix,
                state.weekly_pct,
                state.weekly_reset_unix,
                state.sessions_launched,
                state.rate_limit_hits,
                state.last_updated_unix,
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

impl TelemetryRepository for SqliteRepository {
    fn list_telemetry(&self) -> Result<Vec<TelemetryRecord>, String> {
        let conn = self.conn.lock().unwrap();
        let rows = conn
            .prepare(
                "SELECT id, project_id, task_id, provider_id, provider_name, model, complexity,
                        gate_passed_first_try, estimated_mcp_tokens_saved, rtk_enabled,
                        duration_secs, failure_reason, recorded_at_unix, gate_ran
                 FROM telemetry_records",
            )
            .and_then(|mut s| {
                s.query_map([], Self::read_telemetry_row)?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(Self::to_telemetry).collect()
    }

    fn save_telemetry(&self, record: &TelemetryRecord) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let complexity = Self::encode_enum(&record.complexity)?;
        conn.execute(
            "INSERT INTO telemetry_records (
                 id, project_id, task_id, provider_id, provider_name, model, complexity,
                 gate_passed_first_try, estimated_mcp_tokens_saved, rtk_enabled,
                 duration_secs, failure_reason, recorded_at_unix, gate_ran
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                 gate_ran = excluded.gate_ran,
                 gate_passed_first_try = excluded.gate_passed_first_try,
                 failure_reason = excluded.failure_reason",
            params![
                record.id,
                record.project_id,
                record.task_id,
                record.provider_id,
                record.provider_name,
                record.model,
                complexity,
                i64::from(record.gate_passed_first_try),
                record.estimated_mcp_tokens_saved,
                i64::from(record.rtk_enabled),
                record.duration_secs,
                record.failure_reason,
                record.recorded_at_unix,
                i64::from(record.gate_ran),
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }

    fn list_proposals(&self) -> Result<Vec<ImprovementProposal>, String> {
        let conn = self.conn.lock().unwrap();
        let rows = conn
            .prepare(
                "SELECT id, project_id, kind, title, rationale, suggested_change, status, created_at_unix
                 FROM improvement_proposals",
            )
            .and_then(|mut s| s.query_map([], Self::read_proposal_row)?.collect::<Result<Vec<_>, _>>())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(Self::to_proposal).collect()
    }

    fn find_proposal_by_id(&self, id: &str) -> Result<Option<ImprovementProposal>, String> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .prepare(
                "SELECT id, project_id, kind, title, rationale, suggested_change, status, created_at_unix
                 FROM improvement_proposals WHERE id = ?1",
            )
            .and_then(|mut s| s.query_row([id], Self::read_proposal_row).optional())
            .map_err(|e| e.to_string())?;
        row.map(Self::to_proposal).transpose()
    }

    fn save_proposal(&self, proposal: &ImprovementProposal) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let kind = Self::encode_enum(&proposal.kind)?;
        let status = Self::encode_enum(&proposal.status)?;
        conn.execute(
            "INSERT INTO improvement_proposals (
                 id, project_id, kind, title, rationale, suggested_change, status, created_at_unix
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                 status = excluded.status,
                 title = excluded.title,
                 rationale = excluded.rationale,
                 suggested_change = excluded.suggested_change",
            params![
                proposal.id,
                proposal.project_id,
                kind,
                proposal.title,
                proposal.rationale,
                proposal.suggested_change,
                status,
                proposal.created_at_unix,
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

impl SqliteRepository {
    fn read_input_request_row(row: &Row<'_>) -> rusqlite::Result<(InputRequest, String)> {
        Ok((
            InputRequest {
                id: row.get(0)?,
                task_id: row.get(1)?,
                project_id: row.get(2)?,
                kind: NeedsInputKind::DecisionRequired,
                reason: row.get(4)?,
                question: row.get(5)?,
                answer: row.get(6)?,
                created_at_unix: row.get(7)?,
                answered_at_unix: row.get(8)?,
            },
            row.get(3)?,
        ))
    }

    fn to_input_request(
        (mut request, kind): (InputRequest, String),
    ) -> Result<InputRequest, String> {
        request.kind = Self::decode_enum(&kind)?;
        Ok(request)
    }
}

impl GodModeSettingsRepository for SqliteRepository {
    fn excluded_project_ids(&self) -> Result<Vec<String>, String> {
        let conn = self.conn.lock().unwrap();
        conn.prepare(
            "SELECT project_id FROM god_mode_project_settings WHERE excluded = 1 ORDER BY project_id",
        )
        .and_then(|mut s| s.query_map([], |row| row.get(0))?.collect())
        .map_err(|e| e.to_string())
    }

    fn set_project_excluded(&self, project_id: &str, excluded: bool) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO god_mode_project_settings (project_id, excluded) VALUES (?1, ?2)
             ON CONFLICT(project_id) DO UPDATE SET excluded = excluded.excluded",
            params![project_id, i64::from(excluded)],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

impl InputRequestRepository for SqliteRepository {
    fn list_input_requests(&self) -> Result<Vec<InputRequest>, String> {
        let conn = self.conn.lock().unwrap();
        let rows: Vec<(InputRequest, String)> = conn
            .prepare(&format!(
                "{SELECT_INPUT_REQUESTS} ORDER BY created_at_unix, rowid"
            ))
            .and_then(|mut s| s.query_map([], Self::read_input_request_row)?.collect())
            .map_err(|e| e.to_string())?;
        rows.into_iter().map(Self::to_input_request).collect()
    }

    fn find_input_request(&self, id: &str) -> Result<Option<InputRequest>, String> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .prepare(&format!("{SELECT_INPUT_REQUESTS} WHERE id = ?1"))
            .and_then(|mut s| s.query_row([id], Self::read_input_request_row).optional())
            .map_err(|e| e.to_string())?;
        row.map(Self::to_input_request).transpose()
    }

    fn save_input_request(&self, request: &InputRequest) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let kind = Self::encode_enum(&request.kind)?;
        conn.execute(
            "INSERT INTO input_requests (
                 id, task_id, project_id, kind, reason, question, answer, created_at_unix,
                 answered_at_unix
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
                 answer = excluded.answer,
                 answered_at_unix = excluded.answered_at_unix",
            params![
                request.id,
                request.task_id,
                request.project_id,
                kind,
                request.reason,
                request.question,
                request.answer,
                request.created_at_unix,
                request.answered_at_unix,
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
    fn persists_task_attachments_and_removes_them_with_the_task() {
        let repo = SqliteRepository::in_memory().unwrap();
        ProjectRepository::save(
            &repo,
            &Project::new(
                "p1",
                "Demo",
                "~/demo",
                ProjectKind::GitRepository,
                ProjectPhase::Prioritized,
            )
            .unwrap(),
        )
        .unwrap();
        let mut task = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "With images".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let image = |name: &str, path: &str| TaskAttachment {
            file_name: name.into(),
            mime_type: "image/png".into(),
            size_bytes: 42,
            stored_path: path.into(),
        };
        task.attach(vec![
            image("a.png", "t1/01-a.png"),
            image("b.png", "t1/02-b.png"),
        ]);
        TaskRepository::save(&repo, &task).unwrap();

        let loaded = TaskRepository::find_by_id(&repo, "t1").unwrap().unwrap();
        assert_eq!(loaded.attachments(), task.attachments());
        assert_eq!(
            TaskRepository::list_all(&repo).unwrap()[0]
                .attachments()
                .len(),
            2
        );
        assert_eq!(
            TaskRepository::list_by_project(&repo, "p1").unwrap()[0]
                .attachments()
                .len(),
            2
        );

        // Saving again replaces the rows instead of duplicating them.
        let mut edited = loaded;
        edited.detach("t1/01-a.png");
        TaskRepository::save(&repo, &edited).unwrap();
        let reloaded = TaskRepository::find_by_id(&repo, "t1").unwrap().unwrap();
        assert_eq!(reloaded.attachments().len(), 1);
        assert_eq!(reloaded.attachments()[0].file_name, "b.png");

        TaskDeleter::delete(&repo, "t1").unwrap();
        assert!(TaskRepository::find_by_id(&repo, "t1").unwrap().is_none());
        let orphans: i64 = repo
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM task_attachments", [], |r| r.get(0))
            .unwrap();
        assert_eq!(orphans, 0);
    }

    #[test]
    fn persists_and_loads_projects_tasks_and_sessions_in_sqlite() {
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
            verification_command: Some("sh .gate".into()),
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

        let session = SessionRecord {
            id: "sess-1".into(),
            project_id: "demo-proj".into(),
            task_id: "t1".into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: ModelEffort::Medium,
            mode: ExecutionMode::Conductor,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            log_path: "~/.kleiber/logs/sess-1.jsonl".into(),
            tmux_session: Some("kleiber-sess-1".into()),
            command_preview: "claude --model sonnet".into(),
            started_at_unix: 1000,
            finished_at_unix: None,
            exit_code: None,
            output_summary: "Active".into(),
            worktree_path: None,
        };
        SessionRepository::save(&repo, &session).unwrap();
        assert_eq!(SessionRepository::list(&repo, None).unwrap().len(), 1);
        assert_eq!(
            SessionRepository::list(&repo, Some("demo-proj"))
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            SessionRepository::find_by_id(&repo, "sess-1")
                .unwrap()
                .unwrap()
                .model,
            "sonnet"
        );
        assert!(SessionRepository::find_by_id(&repo, "missing")
            .unwrap()
            .is_none());

        let quota = QuotaState {
            provider_id: "claude-personal".into(),
            available_pct: 62,
            window_5h_pct: 62,
            window_5h_reset_unix: 19_000,
            weekly_pct: 88,
            weekly_reset_unix: 605_800,
            sessions_launched: 2,
            rate_limit_hits: 0,
            last_updated_unix: 1000,
        };
        QuotaRepository::save(&repo, &quota).unwrap();
        assert_eq!(QuotaRepository::list(&repo).unwrap().len(), 1);
        let loaded_quota = QuotaRepository::find_by_provider(&repo, "claude-personal")
            .unwrap()
            .unwrap();
        assert_eq!(loaded_quota.available_pct, 62);
        assert_eq!(loaded_quota.window_5h_pct, 62);
        assert_eq!(loaded_quota.weekly_pct, 88);
        assert!(QuotaRepository::find_by_provider(&repo, "missing")
            .unwrap()
            .is_none());

        let tel = TelemetryRecord {
            id: "tel-1".into(),
            project_id: "demo-proj".into(),
            task_id: "t1".into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            model: "sonnet".into(),
            complexity: TaskComplexity::Standard,
            gate_ran: true,
            gate_passed_first_try: true,
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            duration_secs: 45,
            failure_reason: None,
            recorded_at_unix: 1000,
        };
        TelemetryRepository::save_telemetry(&repo, &tel).unwrap();
        assert_eq!(TelemetryRepository::list_telemetry(&repo).unwrap().len(), 1);

        let prop = ImprovementProposal {
            id: "prop-1".into(),
            project_id: "demo-proj".into(),
            kind: ProposalKind::DowngradeTier,
            title: "Downgrade tier".into(),
            rationale: "Fast passes".into(),
            suggested_change: "Use Standard".into(),
            status: ProposalStatus::Pending,
            created_at_unix: 1000,
        };
        TelemetryRepository::save_proposal(&repo, &prop).unwrap();
        assert_eq!(TelemetryRepository::list_proposals(&repo).unwrap().len(), 1);
        assert_eq!(
            TelemetryRepository::find_proposal_by_id(&repo, "prop-1")
                .unwrap()
                .unwrap()
                .status,
            ProposalStatus::Pending
        );
        assert!(TelemetryRepository::find_proposal_by_id(&repo, "missing")
            .unwrap()
            .is_none());
    }

    #[test]
    fn opens_file_backed_sqlite_database_and_migrates_legacy_quota_columns() {
        let path = std::env::temp_dir()
            .join("kleiber-sqlite-en-test")
            .join("test.db");
        let _ = fs::remove_file(&path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        {
            let legacy = Connection::open(&path).unwrap();
            legacy
                .execute_batch(
                    "CREATE TABLE provider_quotas (
                         provider_id TEXT PRIMARY KEY,
                         available_pct INTEGER NOT NULL,
                         sessions_launched INTEGER NOT NULL,
                         rate_limit_hits INTEGER NOT NULL,
                         last_updated_unix INTEGER NOT NULL
                     );
                     INSERT INTO provider_quotas VALUES ('antigravity', 70, 1, 0, 100);",
                )
                .unwrap();
        }
        let repo = SqliteRepository::open_file(&path).unwrap();
        assert!(ProjectRepository::list(&repo).unwrap().is_empty());
        let migrated = QuotaRepository::find_by_provider(&repo, "antigravity")
            .unwrap()
            .unwrap();
        assert_eq!(migrated.window_5h_pct, 100);
        assert_eq!(migrated.weekly_pct, 100);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
    #[test]
    fn persists_god_mode_settings_input_requests_worktrees_and_task_age_order() {
        use crate::domain::god_mode::{InputRequest, NeedsInputKind};

        let repo = SqliteRepository::in_memory().unwrap();
        let project = Project::new(
            "p1",
            "Demo",
            "~/Projects/demo",
            ProjectKind::GitRepository,
            ProjectPhase::Active,
        )
        .unwrap();
        ProjectRepository::save(&repo, &project).unwrap();

        // Tasks are listed oldest first, even after an older task is updated.
        for id in ["t-old", "t-new"] {
            TaskRepository::save(
                &repo,
                &Task::new(NewTaskInput {
                    id: id.into(),
                    project_id: "p1".into(),
                    external_code: None,
                    title: id.into(),
                    description: String::new(),
                    status: KanbanStatus::Todo,
                    priority: TaskPriority::Medium,
                    complexity: TaskComplexity::Light,
                    verification_command: None,
                    depends_on: vec![],
                    blocked_by: None,
                })
                .unwrap(),
            )
            .unwrap();
        }
        let mut old = TaskRepository::find_by_id(&repo, "t-old").unwrap().unwrap();
        old.block("Needs input").unwrap();
        TaskRepository::save(&repo, &old).unwrap();
        let order: Vec<String> = TaskRepository::list_all(&repo)
            .unwrap()
            .iter()
            .map(|t| t.id().to_string())
            .collect();
        assert_eq!(order, vec!["t-old", "t-new"]);
        let by_project: Vec<String> = TaskRepository::list_by_project(&repo, "p1")
            .unwrap()
            .iter()
            .map(|t| t.id().to_string())
            .collect();
        assert_eq!(by_project, order);

        // Per-project God Mode opt-out.
        assert!(GodModeSettingsRepository::excluded_project_ids(&repo)
            .unwrap()
            .is_empty());
        repo.set_project_excluded("p1", true).unwrap();
        repo.set_project_excluded("p1", true).unwrap();
        assert_eq!(
            GodModeSettingsRepository::excluded_project_ids(&repo).unwrap(),
            vec!["p1".to_string()]
        );
        repo.set_project_excluded("p1", false).unwrap();
        assert!(GodModeSettingsRepository::excluded_project_ids(&repo)
            .unwrap()
            .is_empty());

        // Input requests round-trip, including the answer.
        let mut request = InputRequest::open(
            "t-old",
            "p1",
            NeedsInputKind::CredentialRequired,
            "Credential required by the agent.",
            "Stripe test key?",
            100,
        )
        .unwrap();
        repo.save_input_request(&request).unwrap();
        assert_eq!(
            repo.find_input_request(&request.id).unwrap(),
            Some(request.clone())
        );
        request.answer("Use the sandbox key", 120).unwrap();
        repo.save_input_request(&request).unwrap();
        let all = repo.list_input_requests().unwrap();
        assert_eq!(all, vec![request]);
        assert!(repo.find_input_request("missing").unwrap().is_none());

        // Sessions keep their isolated worktree path.
        let session = SessionRecord {
            id: "s-wt".into(),
            project_id: "p1".into(),
            task_id: "t-new".into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: ModelEffort::Low,
            mode: ExecutionMode::Orchestrator,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 0,
            rtk_enabled: false,
            log_path: "s-wt.jsonl".into(),
            tmux_session: None,
            command_preview: "claude".into(),
            started_at_unix: 1,
            finished_at_unix: None,
            exit_code: None,
            output_summary: String::new(),
            worktree_path: Some("~/.kleiber/worktrees/p1/t-new".into()),
        };
        SessionRepository::save(&repo, &session).unwrap();
        assert_eq!(
            SessionRepository::find_by_id(&repo, "s-wt")
                .unwrap()
                .unwrap()
                .worktree_path
                .as_deref(),
            Some("~/.kleiber/worktrees/p1/t-new")
        );
    }

    #[test]
    fn completion_evidence_persists_and_is_recovered_once_from_past_sessions() {
        let dir = std::env::temp_dir().join(format!("kleiber-sqlite-done-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("legacy.db");
        {
            let repo = SqliteRepository::open_file(&path).unwrap();
            let project = Project::new(
                "p1",
                "p1",
                "~/Projects/p1",
                ProjectKind::GitRepository,
                ProjectPhase::Active,
            )
            .unwrap();
            ProjectRepository::save(&repo, &project).unwrap();
            for id in ["passed", "ungated", "unknown"] {
                TaskRepository::save(&repo, &ordered_task(id, "p1", KanbanStatus::Done)).unwrap();
            }
            let conn = repo.conn.lock().unwrap();
            for (task, summary) in [
                ("passed", "Verification gate passed; task closed."),
                (
                    "ungated",
                    "Task closed (no gate configured) and MEMORY.md updated.",
                ),
                ("unknown", "Session ended."),
            ] {
                conn.execute(
                    "INSERT INTO sessions (id, project_id, task_id, provider_id, provider_name,
                         provider_kind, model, effort, mode, status, allowed_mcps_json,
                         estimated_mcp_tokens_saved, rtk_enabled, log_path, command_preview,
                         started_at_unix, output_summary)
                     VALUES (?1,'p1',?1,'c','C','claude_cli','m','low','conductor','completed',
                         '[]',0,0,'l','c',1,?2)",
                    [task, summary],
                )
                .unwrap();
            }
            conn.execute("ALTER TABLE tasks DROP COLUMN completion", [])
                .unwrap();
        }
        let completion_of = |repo: &SqliteRepository, id: &str| {
            TaskRepository::find_by_id(repo, id)
                .unwrap()
                .unwrap()
                .completion()
        };
        {
            let repo = SqliteRepository::open_file(&path).unwrap();
            assert_eq!(
                completion_of(&repo, "passed"),
                Some(TaskCompletion::GatePassed)
            );
            assert_eq!(
                completion_of(&repo, "ungated"),
                Some(TaskCompletion::NoGate)
            );
            assert_eq!(completion_of(&repo, "unknown"), None);

            let mut reopened = TaskRepository::find_by_id(&repo, "passed")
                .unwrap()
                .unwrap();
            let none = std::collections::HashSet::new();
            reopened.move_to(KanbanStatus::Todo, &none).unwrap();
            reopened.move_to(KanbanStatus::Done, &none).unwrap();
            TaskRepository::save(&repo, &reopened).unwrap();
        }
        let repo = SqliteRepository::open_file(&path).unwrap();
        assert_eq!(completion_of(&repo, "passed"), Some(TaskCompletion::Manual));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn loads_an_older_task_that_depended_on_itself_without_that_dependency() {
        let repo = repo_with_two_projects();
        TaskRepository::save(&repo, &ordered_task("p1-loop", "p1", KanbanStatus::Todo)).unwrap();
        repo.conn
            .lock()
            .unwrap()
            .execute(
                "UPDATE tasks SET external_code = 'loop', depends_on_json = '[\"loop\",\"other\"]'",
                [],
            )
            .unwrap();
        let task = TaskRepository::find_by_id(&repo, "p1-loop")
            .unwrap()
            .unwrap();
        assert_eq!(task.depends_on(), ["other"]);
    }

    #[test]
    fn migrates_legacy_sessions_table_with_a_worktree_path_column() {
        let path = std::env::temp_dir()
            .join(format!("kleiber-sqlite-wt-{}", std::process::id()))
            .join("legacy.db");
        let _ = fs::remove_dir_all(path.parent().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        {
            let legacy = Connection::open(&path).unwrap();
            legacy
                .execute_batch(
                    "CREATE TABLE sessions (
                         id TEXT PRIMARY KEY, project_id TEXT NOT NULL, task_id TEXT NOT NULL,
                         provider_id TEXT NOT NULL, provider_name TEXT NOT NULL,
                         provider_kind TEXT NOT NULL, model TEXT NOT NULL, effort TEXT NOT NULL,
                         mode TEXT NOT NULL, status TEXT NOT NULL, allowed_mcps_json TEXT NOT NULL,
                         estimated_mcp_tokens_saved INTEGER NOT NULL, rtk_enabled INTEGER NOT NULL,
                         log_path TEXT NOT NULL, tmux_session TEXT, command_preview TEXT NOT NULL,
                         started_at_unix INTEGER NOT NULL, finished_at_unix INTEGER,
                         exit_code INTEGER, output_summary TEXT NOT NULL
                     );
                     INSERT INTO sessions VALUES ('s1','p1','t1','claude','Claude','claude_cli',
                         'sonnet','low','conductor','completed','[]',0,1,'s1.jsonl',
                         NULL,'claude',1,2,0,'done');",
                )
                .unwrap();
        }
        let repo = SqliteRepository::open_file(&path).unwrap();
        let migrated = SessionRepository::find_by_id(&repo, "s1").unwrap().unwrap();
        assert_eq!(migrated.worktree_path, None);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    fn ordered_task(id: &str, project_id: &str, status: KanbanStatus) -> Task {
        Task::new(NewTaskInput {
            id: id.into(),
            project_id: project_id.into(),
            external_code: None,
            title: id.into(),
            description: String::new(),
            status,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap()
    }

    fn repo_with_two_projects() -> SqliteRepository {
        let repo = SqliteRepository::in_memory().unwrap();
        for id in ["p1", "p2"] {
            let project = Project::new(
                id,
                id,
                format!("~/Projects/{id}"),
                ProjectKind::GitRepository,
                ProjectPhase::Active,
            )
            .unwrap();
            ProjectRepository::save(&repo, &project).unwrap();
        }
        repo
    }

    fn ids_of(tasks: Vec<Task>) -> Vec<String> {
        tasks.iter().map(|t| t.id().to_string()).collect()
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn new_tasks_are_appended_and_reordering_persists_per_project() {
        let repo = repo_with_two_projects();
        for (id, project) in [("a", "p1"), ("b", "p1"), ("x", "p2"), ("c", "p1")] {
            TaskRepository::save(&repo, &ordered_task(id, project, KanbanStatus::Todo)).unwrap();
        }
        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["a", "b", "c"])
        );

        TaskOrderRepository::reorder(&repo, "p1", &strings(&["c", "a", "b"])).unwrap();

        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["c", "a", "b"])
        );
        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p2").unwrap()),
            strings(&["x"])
        );
        // Updating a task keeps its manual place; a new one still lands last.
        let mut a = TaskRepository::find_by_id(&repo, "a").unwrap().unwrap();
        a.block("Needs input").unwrap();
        TaskRepository::save(&repo, &a).unwrap();
        TaskRepository::save(&repo, &ordered_task("d", "p1", KanbanStatus::Todo)).unwrap();
        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["c", "a", "b", "d"])
        );
    }

    #[test]
    fn reordering_a_subgroup_leaves_the_other_tasks_where_they_were() {
        let repo = repo_with_two_projects();
        for (id, status) in [
            ("t1", KanbanStatus::Todo),
            ("d1", KanbanStatus::Done),
            ("t2", KanbanStatus::Todo),
            ("d2", KanbanStatus::Done),
            ("t3", KanbanStatus::Todo),
        ] {
            TaskRepository::save(&repo, &ordered_task(id, "p1", status)).unwrap();
        }

        TaskOrderRepository::reorder(&repo, "p1", &strings(&["t3", "t1", "t2"])).unwrap();

        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["t3", "d1", "t1", "d2", "t2"])
        );
    }

    #[test]
    fn deleting_a_task_leaves_a_gap_that_does_not_break_ordering() {
        let repo = repo_with_two_projects();
        for id in ["a", "b", "c", "d"] {
            TaskRepository::save(&repo, &ordered_task(id, "p1", KanbanStatus::Todo)).unwrap();
        }
        TaskDeleter::delete(&repo, "b").unwrap();
        TaskOrderRepository::reorder(&repo, "p1", &strings(&["d", "a", "c"])).unwrap();
        TaskRepository::save(&repo, &ordered_task("e", "p1", KanbanStatus::Todo)).unwrap();

        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["d", "a", "c", "e"])
        );
    }

    #[test]
    fn a_failed_reorder_keeps_the_previous_order() {
        let repo = repo_with_two_projects();
        for (id, project) in [("a", "p1"), ("b", "p1"), ("x", "p2")] {
            TaskRepository::save(&repo, &ordered_task(id, project, KanbanStatus::Todo)).unwrap();
        }

        let unknown = TaskOrderRepository::reorder(&repo, "p1", &strings(&["b", "ghost"]));
        assert!(unknown.unwrap_err().contains("ghost"));
        let foreign = TaskOrderRepository::reorder(&repo, "p1", &strings(&["b", "x"]));
        assert!(foreign.unwrap_err().contains("x"));
        let repeated = TaskOrderRepository::reorder(&repo, "p1", &strings(&["b", "b"]));
        assert!(repeated.is_err());

        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["a", "b"])
        );
    }

    #[test]
    fn a_mid_transaction_failure_rolls_back_every_position() {
        let repo = repo_with_two_projects();
        for id in ["a", "b", "c"] {
            TaskRepository::save(&repo, &ordered_task(id, "p1", KanbanStatus::Todo)).unwrap();
        }
        // The second update violates a trigger, after the first one already ran.
        repo.conn
            .lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER block_b BEFORE UPDATE OF position ON tasks
                 WHEN NEW.id = 'b' BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
            )
            .unwrap();

        let result = TaskOrderRepository::reorder(&repo, "p1", &strings(&["c", "b", "a"]));

        assert!(result.unwrap_err().contains("blocked"));
        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["a", "b", "c"])
        );
    }

    #[test]
    fn age_order_ignores_the_manual_order() {
        let repo = repo_with_two_projects();
        for id in ["old", "mid", "new"] {
            TaskRepository::save(&repo, &ordered_task(id, "p1", KanbanStatus::Todo)).unwrap();
        }
        TaskOrderRepository::reorder(&repo, "p1", &strings(&["new", "old", "mid"])).unwrap();

        assert_eq!(
            ids_of(TaskRepository::list_all(&repo).unwrap()),
            strings(&["new", "old", "mid"])
        );
        assert_eq!(
            ids_of(TaskRepository::list_all_by_age(&repo).unwrap()),
            strings(&["old", "mid", "new"])
        );
    }

    #[test]
    fn migrating_a_legacy_database_backfills_positions_in_display_order() {
        let dir = std::env::temp_dir().join(format!("kleiber-sqlite-pos-{}", std::process::id()));
        let path = dir.join("legacy.db");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        {
            let legacy = Connection::open(&path).unwrap();
            legacy
                .execute_batch(
                    "CREATE TABLE projects (
                         id TEXT PRIMARY KEY, name TEXT NOT NULL, relative_path TEXT NOT NULL,
                         kind TEXT NOT NULL, phase TEXT NOT NULL
                     );
                     CREATE TABLE tasks (
                         id TEXT PRIMARY KEY, project_id TEXT NOT NULL, external_code TEXT,
                         title TEXT NOT NULL, description TEXT NOT NULL, status TEXT NOT NULL,
                         priority TEXT NOT NULL, complexity TEXT NOT NULL,
                         verification_command TEXT, depends_on_json TEXT NOT NULL,
                         blocked_by TEXT
                     );
                     INSERT INTO projects VALUES ('p1','p1','~/p1','git_repository','active');
                     INSERT INTO projects VALUES ('p2','p2','~/p2','git_repository','active');
                     INSERT INTO tasks VALUES ('a','p1',NULL,'a','','todo','medium','light',NULL,'[]',NULL);
                     INSERT INTO tasks VALUES ('x','p2',NULL,'x','','todo','medium','light',NULL,'[]',NULL);
                     INSERT INTO tasks VALUES ('b','p1',NULL,'b','','todo','medium','light',NULL,'[]',NULL);
                     INSERT INTO tasks VALUES ('c','p1',NULL,'c','','todo','medium','light',NULL,'[]',NULL);",
                )
                .unwrap();
        }

        let repo = SqliteRepository::open_file(&path).unwrap();
        assert_eq!(
            ids_of(TaskRepository::list_by_project(&repo, "p1").unwrap()),
            strings(&["a", "b", "c"])
        );
        TaskOrderRepository::reorder(&repo, "p1", &strings(&["c", "a", "b"])).unwrap();
        drop(repo);

        // A second start must not backfill again over the manual order.
        let reopened = SqliteRepository::open_file(&path).unwrap();
        assert_eq!(
            ids_of(TaskRepository::list_by_project(&reopened, "p1").unwrap()),
            strings(&["c", "a", "b"])
        );
        TaskRepository::save(&reopened, &ordered_task("d", "p1", KanbanStatus::Todo)).unwrap();
        assert_eq!(
            ids_of(TaskRepository::list_by_project(&reopened, "p1").unwrap()),
            strings(&["c", "a", "b", "d"])
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
