use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::application::kanban::{
    block_task, create_task, export_project_kanban, import_tasks_from_source, list_tasks,
    move_task, read_project_memory, save_project_memory, unblock_task, ImportSummary, KanbanFilter,
};
use crate::application::portfolio::{
    change_project_phase, list_projects, register_project, RegisterProjectCommand,
};
use crate::application::ports::{MemoryStore, TaskImporter};
use crate::application::system_health::{
    get_health_summary, recommend_model_for_task, HealthSummary,
};
use crate::domain::memory::MemoryDocument;
use crate::domain::project::{Project, ProjectPhase};
use crate::domain::routing::{ModelRecommendation, ProviderProfile, TaskComplexity};
use crate::domain::task::{KanbanStatus, NewTaskInput, Task};
use crate::infrastructure::config::LocalConfig;
use crate::infrastructure::importers::features_json::FeaturesJsonImporter;
use crate::infrastructure::importers::markdown_kanban::MarkdownKanbanImporter;
use crate::infrastructure::memory::fs_store::FsMemoryStore;
use crate::infrastructure::persistence::sqlite::SqliteRepository;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportFormat {
    FeaturesJson,
    MarkdownKanban,
}

/// Shared application state wired at Tauri's composition root.
pub struct AppState {
    pub sqlite: Arc<SqliteRepository>,
    pub memory: Arc<dyn MemoryStore>,
    pub max_prioritized: usize,
    pub providers: Vec<ProviderProfile>,
}

impl AppState {
    pub fn from_config(cfg: &LocalConfig) -> Result<Self, String> {
        let sqlite = Arc::new(SqliteRepository::open_file(&cfg.database_path())?);
        Ok(Self {
            sqlite,
            memory: Arc::new(FsMemoryStore),
            max_prioritized: cfg.max_prioritized_projects,
            providers: cfg.providers.clone(),
        })
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self {
            sqlite: Arc::new(SqliteRepository::in_memory().unwrap()),
            memory: Arc::new(FsMemoryStore),
            max_prioritized: 3,
            providers: ProviderProfile::default_reference_profiles(),
        }
    }

    pub fn run_import(
        &self,
        project_id: &str,
        file_path: &str,
        format: ImportFormat,
    ) -> Result<ImportSummary, String> {
        let importer: Box<dyn TaskImporter> = match format {
            ImportFormat::FeaturesJson => Box::new(FeaturesJsonImporter),
            ImportFormat::MarkdownKanban => Box::new(MarkdownKanbanImporter),
        };
        import_tasks_from_source(
            self.sqlite.as_ref(),
            self.sqlite.as_ref(),
            importer.as_ref(),
            project_id,
            file_path,
        )
    }
}

#[tauri::command]
pub fn get_health(state: State<'_, AppState>) -> HealthSummary {
    get_health_summary(state.providers.clone())
}

#[tauri::command]
pub fn recommend_routing(
    state: State<'_, AppState>,
    complexity: TaskComplexity,
    providers: Option<Vec<ProviderProfile>>,
) -> Result<ModelRecommendation, String> {
    let pool = providers.as_deref().unwrap_or(&state.providers);
    recommend_model_for_task(complexity, pool).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_list_projects(state: State<'_, AppState>) -> Result<Vec<Project>, String> {
    list_projects(state.sqlite.as_ref())
}

#[tauri::command]
pub fn cmd_register_project(
    state: State<'_, AppState>,
    command: RegisterProjectCommand,
) -> Result<Project, String> {
    register_project(state.sqlite.as_ref(), command, state.max_prioritized)
}

#[tauri::command]
pub fn cmd_change_project_phase(
    state: State<'_, AppState>,
    project_id: String,
    next_phase: ProjectPhase,
) -> Result<Project, String> {
    change_project_phase(
        state.sqlite.as_ref(),
        &project_id,
        next_phase,
        state.max_prioritized,
    )
}

#[tauri::command]
pub fn cmd_list_tasks(
    state: State<'_, AppState>,
    filter: KanbanFilter,
) -> Result<Vec<Task>, String> {
    list_tasks(state.sqlite.as_ref(), state.sqlite.as_ref(), &filter)
}

#[tauri::command]
pub fn cmd_create_task(state: State<'_, AppState>, input: NewTaskInput) -> Result<Task, String> {
    create_task(state.sqlite.as_ref(), state.sqlite.as_ref(), input)
}

#[tauri::command]
pub fn cmd_move_task(
    state: State<'_, AppState>,
    task_id: String,
    next_status: KanbanStatus,
) -> Result<Task, String> {
    move_task(state.sqlite.as_ref(), &task_id, next_status)
}

#[tauri::command]
pub fn cmd_block_task(
    state: State<'_, AppState>,
    task_id: String,
    reason: String,
) -> Result<Task, String> {
    block_task(state.sqlite.as_ref(), &task_id, &reason)
}

#[tauri::command]
pub fn cmd_unblock_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    unblock_task(state.sqlite.as_ref(), &task_id)
}

#[tauri::command]
pub fn cmd_import_tasks(
    state: State<'_, AppState>,
    project_id: String,
    file_path: String,
    format: ImportFormat,
) -> Result<ImportSummary, String> {
    state.run_import(&project_id, &file_path, format)
}

#[tauri::command]
pub fn cmd_read_memory(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<MemoryDocument, String> {
    read_project_memory(state.sqlite.as_ref(), state.memory.as_ref(), &project_id)
}

#[tauri::command]
pub fn cmd_save_memory(
    state: State<'_, AppState>,
    project_id: String,
    content: String,
) -> Result<MemoryDocument, String> {
    save_project_memory(
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        &project_id,
        &content,
    )
}

#[tauri::command]
pub fn cmd_export_kanban(state: State<'_, AppState>, project_id: String) -> Result<String, String> {
    export_project_kanban(
        state.sqlite.as_ref(),
        state.sqlite.as_ref(),
        state.memory.as_ref(),
        &project_id,
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::domain::project::ProjectKind;

    #[test]
    fn app_state_integrates_sqlite_importers_and_config() {
        let dir = std::env::temp_dir().join("kleiber-cmd-en-integration");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let state = AppState::in_memory();
        register_project(
            state.sqlite.as_ref(),
            RegisterProjectCommand {
                id: "p-int".into(),
                name: "Integration".into(),
                relative_path: dir.to_str().unwrap().to_string(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Prioritized,
            },
            state.max_prioritized,
        )
        .unwrap();

        let json_path = dir.join("FEATURES.json");
        fs::write(&json_path, r#"{"tasks":[{"id":"f1","title":"From json"}]}"#).unwrap();
        let res_json = state
            .run_import(
                "p-int",
                json_path.to_str().unwrap(),
                ImportFormat::FeaturesJson,
            )
            .unwrap();
        assert_eq!(res_json.imported, 1);

        let md_path = dir.join("BOARD.md");
        fs::write(&md_path, "## To Do\n- [ ] From markdown\n").unwrap();
        let res_md = state
            .run_import(
                "p-int",
                md_path.to_str().unwrap(),
                ImportFormat::MarkdownKanban,
            )
            .unwrap();
        assert_eq!(res_md.imported, 1);

        let cfg = LocalConfig {
            data_dir: dir.join("data").to_str().unwrap().to_string(),
            max_prioritized_projects: 2,
            providers: ProviderProfile::default_reference_profiles(),
        };
        let file_state = AppState::from_config(&cfg).unwrap();
        assert_eq!(file_state.max_prioritized, 2);

        let _ = fs::remove_dir_all(&dir);
    }
}
