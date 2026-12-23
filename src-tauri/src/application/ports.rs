use std::collections::HashSet;

use crate::application::worktrees::WorktreeRelease;
use crate::domain::appearance::FontFamily;
use crate::domain::gate::GateEvaluation;
use crate::domain::god_mode::InputRequest;
use crate::domain::handoff::StoredHandoff;
use crate::domain::mcp::McpServerSpec;
use crate::domain::memory::WorkspaceSnapshot;
use crate::domain::permission::TerminalPermissionMode;
use crate::domain::project::{Project, ProjectKind};
use crate::domain::quota::{QuotaReading, QuotaState};
use crate::domain::readiness::ProviderReadiness;
use crate::domain::routing::{ModelRecommendation, ProviderKind, ProviderProfile};
use crate::domain::session::{ExecutionMode, SessionLogEntry, SessionRecord, SessionStatus};
use crate::domain::task::{NewTaskInput, Task};
use crate::domain::telemetry::{ImprovementProposal, TelemetryRecord};
use crate::domain::worktree::{WorktreePlan, WorktreeStatus};

/// Narrow port over the operating system's installed fonts (one entry per face or family).
pub trait SystemFontCatalog: Send + Sync {
    fn installed_faces(&self) -> Result<Vec<FontFamily>, String>;
}

/// Narrow port writing plain UTF-8 text to the host operating system clipboard.
pub trait ClipboardWriter: Send + Sync {
    fn write_text(&self, text: &str) -> Result<(), String>;
}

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
    /// Every task, oldest first, ignoring any manual order. Unattended picking (God Mode, the
    /// batch orchestrator) must use this one: the manual order never decides what runs.
    fn list_all_by_age(&self) -> Result<Vec<Task>, String> {
        self.list_all()
    }
}

/// Persists a manual order for the tasks of one project.
pub trait TaskOrderRepository: Send + Sync {
    /// Gives `ordered_ids` the positions they already own, in that order, in one transaction.
    /// Every id must belong to `project_id`; on any failure the previous order stays intact.
    fn reorder(&self, project_id: &str, ordered_ids: &[String]) -> Result<(), String>;
}

pub fn missing_workspace_error(project_path: &str) -> String {
    format!(
        "Project folder '{project_path}' does not exist. Move it back there, or add the project \
         again from its new location."
    )
}

/// Narrow port for reading/writing MEMORY.md, detecting AGENTS.md, handoffs, and kanban.md.
pub trait MemoryStore: Send + Sync {
    /// Fails with an operator-facing message when the project folder is gone.
    fn ensure_workspace(&self, project_path: &str) -> Result<(), String> {
        if self.workspace_exists(project_path) {
            Ok(())
        } else {
            Err(missing_workspace_error(project_path))
        }
    }
    fn read_memory(&self, project_path: &str) -> Result<Option<String>, String>;
    fn save_memory(&self, project_path: &str, content: &str) -> Result<(), String>;
    fn save_kanban_md(&self, project_path: &str, content: &str) -> Result<String, String>;
    /// Saves a handoff as local user state (never inside the project tree) and returns its path.
    fn save_handoff_md(
        &self,
        project_id: &str,
        filename: &str,
        content: &str,
    ) -> Result<String, String> {
        let _ = content;
        Ok(format!("~/.kleiber/handoffs/{project_id}/{filename}"))
    }
    /// Latest handoff saved for a task; legacy `docs/handoffs/` files of the project are still read.
    fn latest_handoff_md(
        &self,
        project_id: &str,
        project_path: &str,
        task_id: &str,
    ) -> Result<Option<StoredHandoff>, String> {
        let _ = (project_id, project_path, task_id);
        Ok(None)
    }
    /// Moves the project's legacy `docs/handoffs/` files into local user state without
    /// overwriting existing ones; returns how many were moved.
    fn migrate_legacy_handoffs(
        &self,
        project_id: &str,
        project_path: &str,
    ) -> Result<usize, String> {
        let _ = (project_id, project_path);
        Ok(0)
    }
    /// Whether the project folder is still where it was registered.
    fn workspace_exists(&self, project_path: &str) -> bool {
        let _ = project_path;
        true
    }
    fn has_agents_md(&self, project_path: &str) -> bool {
        let _ = project_path;
        false
    }
}

/// Narrow port for one-shot importers (FEATURES.json, Markdown boards, etc.).
pub trait TaskImporter: Send + Sync {
    fn read_from_path(
        &self,
        project_id: &str,
        file_path: &str,
    ) -> Result<Vec<NewTaskInput>, String>;
}

/// Concrete CLI command specification built by an agent adapter (inspectable and testable).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentCommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub working_dir: String,
    pub command_preview: String,
}

/// Execution outcome produced by an agent adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionOutcome {
    pub status: SessionStatus,
    pub exit_code: Option<i32>,
    pub tmux_session: Option<String>,
    pub output_summary: String,
    pub raw_lines: Vec<String>,
}

/// Fresh-context session launch request (compatible with CLI adapters, APIs, and future ACP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRequest {
    pub session_id: String,
    pub working_dir: String,
    pub mode: ExecutionMode,
    pub recommendation: ModelRecommendation,
    pub context_pack_md: String,
    pub allowed_mcps: Vec<String>,
    /// Full catalog definitions for the selected MCP servers (empty when 0 MCPs are selected).
    pub mcp_servers: Vec<McpServerSpec>,
    pub rtk_enabled: bool,
    pub provider_binary: Option<String>,
    pub provider_config_dir: Option<String>,
    pub resume: bool,
    pub resume_message: Option<String>,
    /// Honoured by interactive (Conductor) launches only.
    pub permission_mode: TerminalPermissionMode,
}

/// Provider-agnostic runner port (Claude CLI, Antigravity CLI, Codex, OpenRouter, ACP, etc.).
pub trait AgentRunner: Send + Sync {
    fn provider_kind(&self) -> ProviderKind;
    fn build_command(&self, request: &SessionRequest) -> Result<AgentCommandSpec, String>;
    fn launch_session(&self, request: &SessionRequest) -> Result<SessionOutcome, String>;

    /// Whether the CLI has a saved conversation that a resume can reopen in `working_dir`
    /// (with the provider's profile directory, if any). Adapters that cannot tell assume yes.
    fn has_saved_conversation(&self, _working_dir: &str, _config_dir: Option<&str>) -> bool {
        true
    }
}

/// Extensible registry resolving the concrete adapter for a given ProviderKind.
pub trait RunnerResolver: Send + Sync {
    fn resolve(&self, kind: &ProviderKind) -> Result<&dyn AgentRunner, String>;

    /// Whether an adapter is registered for `kind`.
    fn supports(&self, kind: &ProviderKind) -> bool {
        self.resolve(kind).is_ok()
    }

    /// Deletes the launch files of sessions that are no longer live.
    fn prune_finished_sessions(&self, live_session_ids: &HashSet<String>) {
        let _ = live_session_ids;
    }
}

/// Narrow persistence port for session metadata (full output lives in append-only `.jsonl`).
pub trait SessionRepository: Send + Sync {
    fn list(&self, project_id: Option<&str>) -> Result<Vec<SessionRecord>, String>;
    fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String>;
    fn save(&self, record: &SessionRecord) -> Result<(), String>;
}

/// Narrow append-only log store for structured session events (`.jsonl` on disk).
pub trait SessionLogStore: Send + Sync {
    fn log_path_for(&self, session_id: &str) -> String;
    fn append(&self, session_id: &str, entry: &SessionLogEntry) -> Result<(), String>;
    fn read_recent(
        &self,
        session_id: &str,
        max_entries: usize,
    ) -> Result<Vec<SessionLogEntry>, String>;
}

/// Narrow port summarizing the uncommitted work of a repository working directory.
pub trait RepositoryStateReader: Send + Sync {
    /// Short status plus diff stat of `directory`.
    fn working_state(&self, directory: &str) -> Result<String, String>;
}

/// Narrow persistence port for live subscription/provider quota accounting.
pub trait QuotaRepository: Send + Sync {
    fn list(&self) -> Result<Vec<QuotaState>, String>;
    fn find_by_provider(&self, provider_id: &str) -> Result<Option<QuotaState>, String>;
    fn save(&self, state: &QuotaState) -> Result<(), String>;
}

/// Narrow port querying real-time subscription quotas from documented provider CLIs.
pub trait QuotaProbe: Send + Sync {
    fn probe_provider(
        &self,
        profile: &ProviderProfile,
        binary: Option<&str>,
        config_dir: Option<&str>,
    ) -> Result<Option<QuotaReading>, String>;
}

/// Narrow port for detecting and running deterministic project verification gates (`.gate` / `.puerta`).
pub trait GateRunner: Send + Sync {
    fn detect_gate_command(&self, project_path: &str) -> Option<String>;
    fn run_gate(&self, project_path: &str, command: &str) -> Result<GateEvaluation, String>;
}

/// Narrow persistence port for execution telemetry and human-approved improvement proposals.
pub trait TelemetryRepository: Send + Sync {
    fn list_telemetry(&self) -> Result<Vec<TelemetryRecord>, String>;
    fn save_telemetry(&self, record: &TelemetryRecord) -> Result<(), String>;
    fn list_proposals(&self) -> Result<Vec<ImprovementProposal>, String>;
    fn find_proposal_by_id(&self, id: &str) -> Result<Option<ImprovementProposal>, String>;
    fn save_proposal(&self, proposal: &ImprovementProposal) -> Result<(), String>;
}

/// Narrow notification port (e.g. `ntfy` mobile push notifications when a batch finishes or blocks).
pub trait Notifier: Send + Sync {
    fn notify(&self, title: &str, message: &str, priority: &str) -> Result<bool, String>;
}

/// Narrow filesystem port for syncing portable `SKILL.md` templates into a project workspace.
pub trait SkillSyncStore: Send + Sync {
    fn write_skill_file(
        &self,
        project_path: &str,
        relative_path: &str,
        content: &str,
    ) -> Result<String, String>;
}

/// Narrow port inspecting a project directory (README, Git metadata, gate file) to bootstrap MEMORY.md.
pub trait WorkspaceInspector: Send + Sync {
    fn inspect(&self, project_path: &str, kind: ProjectKind) -> WorkspaceSnapshot;
}

/// Narrow port checking whether an external detached terminal session (e.g. `tmux`) is still alive.
pub trait SessionLivenessProbe: Send + Sync {
    fn is_tmux_session_alive(&self, tmux_session: &str) -> bool;

    /// Returns true when the command inside the tmux pane has exited (e.g. under `remain-on-exit`).
    fn is_tmux_pane_dead(&self, _tmux_session: &str) -> bool {
        false
    }

    /// Captures recent visible pane output for a detached tmux session.
    fn capture_tmux_pane(&self, _tmux_session: &str) -> Result<String, String> {
        Ok(String::new())
    }
}

/// Narrow port probing CLI installation and official authentication status for a provider.
pub trait ProviderReadinessProbe: Send + Sync {
    fn check_provider(
        &self,
        profile: &ProviderProfile,
        binary: Option<&str>,
        config_dir: Option<&str>,
    ) -> ProviderReadiness;
}

/// Narrow port running a single fast, zero-MCP scoping turn against a configured provider CLI.
pub trait TriageRunner: Send + Sync {
    /// Whether this runner can scope tasks through `kind`; unsupported providers are skipped.
    fn supports(&self, _kind: &ProviderKind) -> bool {
        true
    }
    fn run_scoping_prompt(
        &self,
        working_dir: &str,
        recommendation: &ModelRecommendation,
        binary: Option<&str>,
        config_dir: Option<&str>,
        prompt: &str,
    ) -> Result<String, String>;
}

/// Filesystem state of a candidate local target directory before onboarding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryState {
    Missing,
    EmptyDir,
    NonEmptyDir,
    NotADirectory,
}

/// Narrow port for local workspace filesystem and Git provisioning (clone, mkdir, git init).
pub trait WorkspaceProvisioner: Send + Sync {
    fn inspect_directory(&self, path: &str) -> Result<DirectoryState, String>;
    fn is_git_repository(&self, path: &str) -> bool;
    fn create_directory(&self, path: &str) -> Result<(), String>;
    fn clone_repository(&self, url: &str, target_path: &str) -> Result<(), String>;
    fn init_git_repository(&self, path: &str) -> Result<(), String>;
}

/// Narrow port for a project's `KLEIBER.md` conventions file and its local Git excludes.
pub trait ConventionsStore: Send + Sync {
    fn has_conventions(&self, project_path: &str) -> bool;
    fn read_conventions(&self, project_path: &str) -> Result<Option<String>, String>;
    fn write_conventions(&self, project_path: &str, content: &str) -> Result<(), String>;
    /// Lists `patterns` in the repository's `.git/info/exclude` (idempotent).
    fn exclude_from_git(&self, project_path: &str, patterns: &[&str]) -> Result<(), String>;
}

/// Narrow port telling which Git hosting owners (users/organizations) belong to the user.
pub trait GitHostIdentity: Send + Sync {
    /// Own owner names; empty when they cannot be determined.
    fn own_owners(&self) -> Vec<String>;
}

/// Narrow port for interactively picking a local directory from the OS file dialog.
pub trait DirectoryPicker: Send + Sync {
    fn pick_directory(&self) -> Result<Option<String>, String>;
}

/// Narrow port over Git worktrees isolating concurrent sessions in the same repository.
pub trait WorktreeManager: Send + Sync {
    /// Creates (or reuses) the worktree for `plan` on its dedicated branch and returns its path.
    fn ensure_worktree(&self, repo_path: &str, plan: &WorktreePlan) -> Result<String, String>;
    /// Reports uncommitted changes and commits on `branch` not yet in the main working tree.
    fn status(
        &self,
        repo_path: &str,
        worktree_path: &str,
        branch: &str,
    ) -> Result<WorktreeStatus, String>;
    /// Fast-forwards the main working tree to `branch`; returns false when that is impossible.
    fn fast_forward(&self, repo_path: &str, branch: &str) -> Result<bool, String>;
    /// Removes the worktree and, when given, deletes its branch.
    fn remove(
        &self,
        repo_path: &str,
        worktree_path: &str,
        delete_branch: Option<&str>,
    ) -> Result<(), String>;
}

/// Narrow persistence port for per-project God Mode preferences.
pub trait GodModeSettingsRepository: Send + Sync {
    fn excluded_project_ids(&self) -> Result<Vec<String>, String>;
    fn set_project_excluded(&self, project_id: &str, excluded: bool) -> Result<(), String>;
}

/// Narrow persistence port for questions God Mode raised and the human's answers.
pub trait InputRequestRepository: Send + Sync {
    fn list_input_requests(&self) -> Result<Vec<InputRequest>, String>;
    fn find_input_request(&self, id: &str) -> Result<Option<InputRequest>, String>;
    fn save_input_request(&self, request: &InputRequest) -> Result<(), String>;
}

/// Narrow port terminating the OS process behind a running autonomous session.
pub trait SessionTerminator: Send + Sync {
    /// Returns true when a live process was found and signalled.
    fn terminate(&self, session_id: &str) -> Result<bool, String>;
}

/// Narrow clock port so time-dependent use cases stay deterministic under test.
pub trait Clock: Send + Sync {
    fn now_unix(&self) -> u64;
}

/// Real wall clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }
}

/// Local store for the images attached to tasks, keyed by relative `stored_path`.
pub trait AttachmentStore: Send + Sync {
    /// Size in bytes of a file the operator picked or dropped.
    fn source_size(&self, source_path: &str) -> Result<u64, String>;
    fn read_source(&self, source_path: &str) -> Result<Vec<u8>, String>;
    /// Copies a picked file into the store at `stored_path`.
    fn store(&self, source_path: &str, stored_path: &str) -> Result<(), String>;
    fn read_stored(&self, stored_path: &str) -> Result<Vec<u8>, String>;
    fn remove(&self, stored_path: &str) -> Result<(), String>;
    /// Removes every image of a task. Missing folders are not an error.
    fn remove_task(&self, task_id: &str) -> Result<(), String>;
    /// Absolute location of a stored image, for agents to open.
    fn absolute_path(&self, stored_path: &str) -> String;
}

/// Deletes a task row (and with it the rows that belong to it).
pub trait TaskDeleter: Send + Sync {
    fn delete(&self, task_id: &str) -> Result<(), String>;
}

/// Native file chooser for images; `Ok(vec![])` means the operator cancelled.
pub trait ImagePicker: Send + Sync {
    fn pick_images(&self) -> Result<Vec<String>, String>;
}

/// Narrow port letting God Mode inspect, reply to, and cleanly close live manual (`tmux`) sessions.
pub trait ManualSessionController: Send + Sync {
    /// Captures the visible terminal pane of a live manual session.
    fn capture_pane(&self, tmux_session: &str) -> Result<String, String>;
    /// Sends a line of operator input (followed by Enter) into a live manual session.
    fn send_input(&self, tmux_session: &str, input: &str) -> Result<(), String>;
    /// Detaches any attached PTY and terminates the manual `tmux` session cleanly.
    fn close_session(&self, tmux_session: &str) -> Result<(), String>;
}

/// Narrow local Markdown persistence port for each project's single live Project Lead thread.
pub trait LeadThreadStore: Send + Sync {
    fn thread_path_for(&self, project_id: &str) -> String;
    fn read_thread(&self, project_id: &str) -> Result<Option<String>, String>;
    fn write_thread(&self, project_id: &str, markdown: &str) -> Result<String, String>;
    /// Rewrites the thread from its current content as one step, so concurrent writers
    /// (a Lead turn, a gate result, a closed task) never drop each other's messages.
    fn update_thread(
        &self,
        project_id: &str,
        update: &mut dyn FnMut(Option<String>) -> String,
    ) -> Result<(), String>;
}

/// Closes a task the same way "Mark Done" does: live terminals, worktrees and open questions.
pub trait TaskCloser {
    fn close_task(&self, task_id: &str) -> Result<Vec<WorktreeRelease>, String>;
}
