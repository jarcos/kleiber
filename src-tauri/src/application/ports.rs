use crate::domain::project::Project;
use crate::domain::routing::{ModelRecommendation, ProviderKind};
use crate::domain::task::{NewTaskInput, Task};

/// Narrow persistence port for the project portfolio.
pub trait ProjectRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Project>, String>;
    fn find_by_id(&self, id: &str) -> Result<Option<Project>, String>;
    fn save(&self, project: &Project) -> Result<(), String>;
}

/// Narrow persistence port for unified Kanban tasks.
pub trait TaskRepository: Send + Sync {
    fn list_all(&self) -> Result<Vec<Task>, String>;
    fn list_by_project(&self, project_id: &str) -> Result<Vec<Task>, String>;
    fn find_by_id(&self, id: &str) -> Result<Option<Task>, String>;
    fn save(&self, task: &Task) -> Result<(), String>;
}

/// Narrow port for reading/writing MEMORY.md and exporting kanban.md.
pub trait MemoryStore: Send + Sync {
    fn read_memory(&self, project_path: &str) -> Result<Option<String>, String>;
    fn save_memory(&self, project_path: &str, content: &str) -> Result<(), String>;
    fn save_kanban_md(&self, project_path: &str, content: &str) -> Result<String, String>;
}

/// Narrow port for one-shot importers (FEATURES.json, Markdown boards, etc.).
pub trait TaskImporter: Send + Sync {
    fn read_from_path(
        &self,
        project_id: &str,
        file_path: &str,
    ) -> Result<Vec<NewTaskInput>, String>;
}

/// Fresh-context session launch request (compatible with CLI adapters, APIs, and future ACP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRequest {
    pub working_dir: String,
    pub recommendation: ModelRecommendation,
    pub context_pack_md: String,
    pub allowed_mcps: Vec<String>,
}

/// Provider-agnostic runner port (Claude CLI, Antigravity CLI, Codex, OpenRouter, ACP, etc.).
pub trait AgentRunner: Send + Sync {
    fn provider_kind(&self) -> ProviderKind;
    fn launch_session(&self, request: &SessionRequest) -> Result<String, String>;
}
