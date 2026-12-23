use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::application::attachments::{add_task_attachments, check_attachable_sources};
use crate::application::kanban::read_project_memory;
use crate::application::ports::{
    AttachmentStore, MemoryStore, ProjectRepository, QuotaRepository, TaskRepository, TriageRunner,
};
use crate::application::quota::{profiles_with_live_quotas, record_launch_quota};
use crate::application::sessions::ProviderRuntimeSettings;
use crate::domain::routing::{
    ModelEffort, ModelRecommendation, ProviderProfile, RoutingPolicy, TaskComplexity,
};
use crate::domain::task::{NewTaskInput, Task};
use crate::domain::triage::{TriagePromptBuilder, TriageTurn};

/// Request for a semantic task-scoping (triage) turn inside a project's fresh context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriageSessionRequest {
    pub project_id: String,
    pub existing_task_id: Option<String>,
    pub user_prompt: String,
    pub history: Vec<TriageTurn>,
    pub provider_override: Option<String>,
    /// Local image files to attach to the task this turn creates or refines.
    #[serde(default)]
    pub attachment_paths: Vec<String>,
}

/// Result of a semantic task-scoping turn: the persisted board task plus conversational follow-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriageSessionResponse {
    pub task: Task,
    pub created: bool,
    pub provider_name: String,
    pub model: String,
    pub assistant_reply: String,
    pub follow_up_questions: Vec<String>,
    pub history: Vec<TriageTurn>,
    /// Set when the task was saved but its images could not be attached.
    #[serde(default)]
    pub attachment_error: Option<String>,
}

pub struct TriageUseCaseContext<'a> {
    pub projects: &'a dyn ProjectRepository,
    pub tasks: &'a dyn TaskRepository,
    pub memory: &'a dyn MemoryStore,
    pub quotas: &'a dyn QuotaRepository,
    pub triage_runner: &'a dyn TriageRunner,
    pub attachments: &'a dyn AttachmentStore,
    pub providers: &'a [ProviderProfile],
    pub runtime_settings: &'a [ProviderRuntimeSettings],
}

fn now_unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn select_scoping_recommendation(
    profiles: &[ProviderProfile],
    runner: &dyn TriageRunner,
    provider_override: Option<&str>,
) -> Result<ModelRecommendation, String> {
    if let Some(pid) = provider_override.map(str::trim).filter(|s| !s.is_empty()) {
        let profile = profiles
            .iter()
            .find(|p| p.id == pid && p.enabled)
            .ok_or_else(|| format!("provider '{pid}' is not enabled"))?;
        if !runner.supports(&profile.kind) {
            return Err(format!(
                "{} cannot scope tasks yet: its adapter is not available in this version of Kleiber. Pick Claude Code, Antigravity or Codex CLI for this task.",
                profile.display_name
            ));
        }
        return Ok(ModelRecommendation {
            provider_id: profile.id.clone(),
            provider_name: profile.display_name.clone(),
            provider_kind: profile.kind.clone(),
            model: profile.models.light.clone(),
            effort: ModelEffort::Low,
            reason: "Manual provider selection for task scoping".to_string(),
        });
    }
    // Providers without a scoping adapter stay configured but never block task creation.
    let capable: Vec<ProviderProfile> = profiles
        .iter()
        .filter(|p| runner.supports(&p.kind))
        .cloned()
        .collect();
    if capable.iter().all(|p| !p.enabled) {
        return Err(
            "No enabled provider can scope tasks yet. Enable Claude Code, Antigravity or Codex CLI in Settings → Providers."
                .to_string(),
        );
    }
    RoutingPolicy::recommend(TaskComplexity::Light, &capable).map_err(|e| e.to_string())
}

/// Runs a semantic task-creation or task-refinement turn with a project-aware agent.
/// Persists the resulting task directly into SQLite (in `Todo`, `AwaitingDecision`, or `InProgress`
/// if execution was explicitly started) so the board always reflects reality.
pub fn run_triage_turn(
    ctx: &TriageUseCaseContext<'_>,
    request: &TriageSessionRequest,
) -> Result<TriageSessionResponse, String> {
    let prompt_clean = request.user_prompt.trim();
    if prompt_clean.is_empty() {
        return Err("prompt cannot be empty".to_string());
    }

    let project = ctx
        .projects
        .find_by_id(&request.project_id)?
        .ok_or_else(|| format!("project '{}' does not exist", request.project_id))?;

    let existing_task = match &request.existing_task_id {
        Some(tid) => ctx.tasks.find_by_id(tid)?,
        None => None,
    };

    ctx.memory.ensure_workspace(project.relative_path())?;
    // A bad image fails here, before the agent is asked anything.
    check_attachable_sources(
        ctx.tasks,
        ctx.attachments,
        existing_task.as_ref().map(|t| t.id()),
        &request.attachment_paths,
    )?;

    let memory_doc = read_project_memory(ctx.projects, ctx.memory, project.id())?;
    let has_agents = ctx.memory.has_agents_md(project.relative_path());

    let mut history = request.history.clone();
    history.push(TriageTurn {
        role: "user".to_string(),
        content: prompt_clean.to_string(),
    });

    let live_profiles = profiles_with_live_quotas(ctx.quotas, ctx.providers)?;
    let recommendation = select_scoping_recommendation(
        &live_profiles,
        ctx.triage_runner,
        request.provider_override.as_deref(),
    )?;
    let runtime = ctx
        .runtime_settings
        .iter()
        .find(|r| r.provider_id == recommendation.provider_id);

    let full_prompt = TriagePromptBuilder::build_scoping_prompt(
        &project,
        &memory_doc.content,
        has_agents,
        &history,
        existing_task.as_ref(),
        &request.attachment_paths,
    );

    let raw_output = ctx.triage_runner.run_scoping_prompt(
        project.relative_path(),
        &recommendation,
        runtime.and_then(|r| r.binary.as_deref()),
        runtime.and_then(|r| r.config_dir.as_deref()),
        &full_prompt,
    )?;

    let draft = TriagePromptBuilder::parse_agent_draft(&raw_output, prompt_clean);
    let status = TriagePromptBuilder::target_status(&draft);

    let created = existing_task.is_none();
    let task_id = existing_task
        .as_ref()
        .map(|t| t.id().to_string())
        .unwrap_or_else(|| format!("{}-t{}", project.id(), now_unix_millis()));
    let external_code = existing_task
        .as_ref()
        .and_then(|t| t.external_code().map(str::to_string));
    let depends_on = existing_task
        .as_ref()
        .map(|t| t.depends_on().to_vec())
        .unwrap_or_default();

    let mut task = Task::new(NewTaskInput {
        id: task_id,
        project_id: project.id().to_string(),
        external_code,
        title: draft.title,
        description: draft.description,
        status,
        priority: draft.priority,
        complexity: draft.complexity,
        verification_command: draft.verification_command,
        depends_on,
        blocked_by: draft.blocked_by,
    })
    .map_err(|e| e.to_string())?;

    // Refining rewrites the task from the agent's draft; its images must survive.
    if let Some(existing) = existing_task.as_ref() {
        task.attach(existing.attachments().to_vec());
    }
    ctx.tasks.save(&task)?;
    let attachment_error = match add_task_attachments(
        ctx.tasks,
        ctx.attachments,
        task.id(),
        &request.attachment_paths,
    ) {
        Ok(with_images) => {
            task = with_images;
            None
        }
        Err(e) => Some(e),
    };
    let _ = record_launch_quota(
        ctx.quotas,
        ctx.providers,
        &recommendation.provider_id,
        TaskComplexity::Light,
        false,
    );

    history.push(TriageTurn {
        role: "assistant".to_string(),
        content: draft.assistant_reply.clone(),
    });

    Ok(TriageSessionResponse {
        task,
        created,
        provider_name: recommendation.provider_name,
        model: recommendation.model,
        assistant_reply: draft.assistant_reply,
        follow_up_questions: draft.follow_up_questions,
        history,
        attachment_error,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::quota::QuotaState;
    use crate::domain::routing::ProviderKind;
    use crate::domain::task::KanbanStatus;

    struct FakeProjects(Vec<Project>);
    impl ProjectRepository for FakeProjects {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(self.0.clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self.0.iter().find(|p| p.id() == id).cloned())
        }
        fn save(&self, _: &Project) -> Result<(), String> {
            Ok(())
        }
    }

    struct FakeTasks(Mutex<Vec<Task>>);
    impl TaskRepository for FakeTasks {
        fn list_all(&self) -> Result<Vec<Task>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn list_by_project(&self, pid: &str) -> Result<Vec<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|t| t.project_id() == pid)
                .cloned()
                .collect())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|t| t.id() == id)
                .cloned())
        }
        fn save(&self, task: &Task) -> Result<(), String> {
            let mut g = self.0.lock().unwrap();
            g.retain(|t| t.id() != task.id());
            g.push(task.clone());
            Ok(())
        }
    }

    struct FakeMemory;
    impl MemoryStore for FakeMemory {
        fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some("# MEMORY.md\n- Tauri v2 app".into()))
        }
        fn save_memory(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
            Ok("kanban.md".into())
        }
        fn has_agents_md(&self, _: &str) -> bool {
            true
        }
    }

    struct FakeQuotas(Mutex<HashMap<String, QuotaState>>);
    impl QuotaRepository for FakeQuotas {
        fn list(&self) -> Result<Vec<QuotaState>, String> {
            Ok(self.0.lock().unwrap().values().cloned().collect())
        }
        fn find_by_provider(&self, id: &str) -> Result<Option<QuotaState>, String> {
            Ok(self.0.lock().unwrap().get(id).cloned())
        }
        fn save(&self, s: &QuotaState) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .insert(s.provider_id.clone(), s.clone());
            Ok(())
        }
    }

    /// Store that holds nothing: the tests that attach images use `DiskImages` instead.
    struct NoImages;
    impl AttachmentStore for NoImages {
        fn source_size(&self, _: &str) -> Result<u64, String> {
            Err("no such file".into())
        }
        fn read_source(&self, _: &str) -> Result<Vec<u8>, String> {
            Err("no such file".into())
        }
        fn store(&self, _: &str, _: &str) -> Result<(), String> {
            Err("read-only".into())
        }
        fn read_stored(&self, _: &str) -> Result<Vec<u8>, String> {
            Err("missing".into())
        }
        fn remove(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn remove_task(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn absolute_path(&self, p: &str) -> String {
            p.into()
        }
    }

    struct FakeTriageRunner(Mutex<Vec<String>>);
    impl TriageRunner for FakeTriageRunner {
        fn run_scoping_prompt(
            &self,
            _: &str,
            _: &ModelRecommendation,
            _: Option<&str>,
            _: Option<&str>,
            _: &str,
        ) -> Result<String, String> {
            Ok(self.0.lock().unwrap().remove(0))
        }
    }

    #[test]
    fn creates_and_refines_scoped_task_on_board_respecting_session_purpose() {
        let project = Project::new(
            "kleiber",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let projects = FakeProjects(vec![project]);
        let tasks = FakeTasks(Mutex::new(vec![]));
        let quotas = FakeQuotas(Mutex::new(HashMap::new()));
        let profiles = ProviderProfile::default_reference_profiles();

        let turn1_reply = r#"```json
{
  "title": "Signed macOS DMG release & GitHub download workflow",
  "description": "Configure Tauri DMG bundle + Apple Developer signing + GitHub Release artifact.",
  "priority": "high",
  "complexity": "deep",
  "verification_command": "sh .gate",
  "blocked_by": null,
  "started_execution": false,
  "assistant_reply": "Created the signed DMG release task in To Do. Share your Apple Team ID if you want it added, or close this scoping session.",
  "follow_up_questions": ["Should releases trigger on git tags v*?"]
}
```"#;

        let turn2_reply = r#"```json
{
  "title": "Signed macOS DMG release & GitHub Releases on v* tags",
  "description": "Trigger on v* tags, sign with Apple Developer ID, notarize, and upload DMG.",
  "priority": "high",
  "complexity": "deep",
  "verification_command": "sh .gate",
  "blocked_by": null,
  "started_execution": true,
  "assistant_reply": "Updated task with v* tag trigger and marked In Progress as requested.",
  "follow_up_questions": []
}
```"#;

        let runner = FakeTriageRunner(Mutex::new(vec![
            turn1_reply.to_string(),
            turn2_reply.to_string(),
        ]));
        let ctx = TriageUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            quotas: &quotas,
            triage_runner: &runner,
            attachments: &NoImages,
            providers: &profiles,
            runtime_settings: &[],
        };

        assert!(run_triage_turn(
            &ctx,
            &TriageSessionRequest {
                project_id: "kleiber".into(),
                existing_task_id: None,
                user_prompt: "   ".into(),
                history: vec![],
                provider_override: None,
                attachment_paths: vec![],
            }
        )
        .is_err());

        let first = run_triage_turn(
            &ctx,
            &TriageSessionRequest {
                project_id: "kleiber".into(),
                existing_task_id: None,
                user_prompt: "Prepare a signed DMG release on GitHub".into(),
                history: vec![],
                provider_override: Some("claude-personal".into()),
                attachment_paths: vec![],
            },
        )
        .unwrap();
        assert!(first.created);
        assert_eq!(first.task.status(), KanbanStatus::Todo);
        assert_eq!(tasks.list_all().unwrap().len(), 1);

        let refined = run_triage_turn(
            &ctx,
            &TriageSessionRequest {
                project_id: "kleiber".into(),
                existing_task_id: Some(first.task.id().to_string()),
                user_prompt: "Yes, trigger on v* tags and start working on it now".into(),
                history: first.history,
                provider_override: None,
                attachment_paths: vec![],
            },
        )
        .unwrap();
        assert!(!refined.created);
        assert_eq!(refined.task.id(), first.task.id());
        assert_eq!(refined.task.status(), KanbanStatus::InProgress);
        assert_eq!(tasks.list_all().unwrap().len(), 1);
    }

    struct LimitedTriageRunner {
        reply: String,
        used: Mutex<Vec<String>>,
    }
    impl TriageRunner for LimitedTriageRunner {
        fn supports(&self, kind: &ProviderKind) -> bool {
            matches!(kind, ProviderKind::ClaudeCli | ProviderKind::AgyCli)
        }
        fn run_scoping_prompt(
            &self,
            _: &str,
            recommendation: &ModelRecommendation,
            _: Option<&str>,
            _: Option<&str>,
            _: &str,
        ) -> Result<String, String> {
            self.used
                .lock()
                .unwrap()
                .push(recommendation.provider_id.clone());
            Ok(self.reply.clone())
        }
    }

    fn codex_profile(quota: u8) -> ProviderProfile {
        let mut profile = ProviderProfile::default_reference_profiles().remove(0);
        profile.id = "codex".into();
        profile.display_name = "Codex CLI".into();
        profile.kind = ProviderKind::CodexCli;
        profile.available_quota_pct = quota;
        profile
    }

    fn kleiber_project() -> FakeProjects {
        FakeProjects(vec![Project::new(
            "kleiber",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap()])
    }

    fn scoping_request(provider_override: Option<&str>) -> TriageSessionRequest {
        TriageSessionRequest {
            project_id: "kleiber".into(),
            existing_task_id: None,
            user_prompt: "Fix the login bug".into(),
            history: vec![],
            provider_override: provider_override.map(str::to_string),
            attachment_paths: vec![],
        }
    }

    const SCOPED_REPLY: &str = r#"{"title":"Fix login","description":"d","priority":"high","complexity":"standard","verification_command":"sh .gate","blocked_by":null,"started_execution":false,"assistant_reply":"ok","follow_up_questions":[]}"#;

    #[test]
    fn a_configured_provider_without_a_triage_runner_never_blocks_task_creation() {
        let projects = kleiber_project();
        let tasks = FakeTasks(Mutex::new(vec![]));
        let quotas = FakeQuotas(Mutex::new(HashMap::new()));
        let mut profiles = ProviderProfile::default_reference_profiles();
        profiles.push(codex_profile(100));
        profiles.iter_mut().for_each(|p| {
            if p.kind != ProviderKind::CodexCli {
                p.available_quota_pct = 40;
            }
        });
        let runner = LimitedTriageRunner {
            reply: SCOPED_REPLY.into(),
            used: Mutex::new(vec![]),
        };
        let ctx = TriageUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            quotas: &quotas,
            triage_runner: &runner,
            attachments: &NoImages,
            providers: &profiles,
            runtime_settings: &[],
        };

        let response = run_triage_turn(&ctx, &scoping_request(None)).unwrap();

        assert!(response.created);
        assert_eq!(tasks.list_all().unwrap().len(), 1);
        assert_ne!(runner.used.lock().unwrap()[0], "codex");
    }

    #[test]
    fn explicitly_picking_a_provider_without_a_triage_runner_explains_what_is_missing() {
        let projects = kleiber_project();
        let tasks = FakeTasks(Mutex::new(vec![]));
        let quotas = FakeQuotas(Mutex::new(HashMap::new()));
        let mut profiles = ProviderProfile::default_reference_profiles();
        profiles.push(codex_profile(100));
        let runner = LimitedTriageRunner {
            reply: SCOPED_REPLY.into(),
            used: Mutex::new(vec![]),
        };
        let ctx = TriageUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            quotas: &quotas,
            triage_runner: &runner,
            attachments: &NoImages,
            providers: &profiles,
            runtime_settings: &[],
        };

        let err = run_triage_turn(&ctx, &scoping_request(Some("codex"))).unwrap_err();

        assert!(err.contains("Codex CLI"), "{err}");
        assert!(err.contains("cannot scope tasks yet"), "{err}");
        assert!(tasks.list_all().unwrap().is_empty());
    }

    #[test]
    fn when_no_enabled_provider_can_scope_tasks_the_error_says_so() {
        let projects = kleiber_project();
        let tasks = FakeTasks(Mutex::new(vec![]));
        let quotas = FakeQuotas(Mutex::new(HashMap::new()));
        let profiles = vec![codex_profile(100)];
        let runner = LimitedTriageRunner {
            reply: SCOPED_REPLY.into(),
            used: Mutex::new(vec![]),
        };
        let ctx = TriageUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            quotas: &quotas,
            triage_runner: &runner,
            attachments: &NoImages,
            providers: &profiles,
            runtime_settings: &[],
        };

        let err = run_triage_turn(&ctx, &scoping_request(None)).unwrap_err();

        assert!(
            err.contains("Claude Code, Antigravity or Codex CLI"),
            "{err}"
        );
    }

    /// In-memory image store: `files` are the picked sources, `stored` what was copied.
    #[derive(Default)]
    struct MemImages {
        files: HashMap<String, usize>,
        stored: Mutex<Vec<String>>,
        fail_copy: bool,
    }
    impl AttachmentStore for MemImages {
        fn source_size(&self, p: &str) -> Result<u64, String> {
            self.files
                .get(p)
                .map(|n| *n as u64)
                .ok_or_else(|| "no such file".to_string())
        }
        fn read_source(&self, _: &str) -> Result<Vec<u8>, String> {
            Ok(vec![1])
        }
        fn store(&self, _: &str, to: &str) -> Result<(), String> {
            if self.fail_copy {
                return Err("disk full".into());
            }
            self.stored.lock().unwrap().push(to.to_string());
            Ok(())
        }
        fn read_stored(&self, _: &str) -> Result<Vec<u8>, String> {
            Ok(vec![1])
        }
        fn remove(&self, p: &str) -> Result<(), String> {
            self.stored.lock().unwrap().retain(|s| s != p);
            Ok(())
        }
        fn remove_task(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn absolute_path(&self, p: &str) -> String {
            p.into()
        }
    }

    struct PromptSpy {
        reply: String,
        prompts: Mutex<Vec<String>>,
    }
    impl TriageRunner for PromptSpy {
        fn run_scoping_prompt(
            &self,
            _: &str,
            _: &ModelRecommendation,
            _: Option<&str>,
            _: Option<&str>,
            prompt: &str,
        ) -> Result<String, String> {
            self.prompts.lock().unwrap().push(prompt.to_string());
            Ok(self.reply.clone())
        }
    }

    fn with_paths(paths: &[&str], existing: Option<&str>) -> TriageSessionRequest {
        let mut request = scoping_request(None);
        request.attachment_paths = paths.iter().map(|p| p.to_string()).collect();
        request.existing_task_id = existing.map(str::to_string);
        request
    }

    #[test]
    fn scopes_a_task_with_images_and_keeps_them_when_it_is_refined() {
        let projects = kleiber_project();
        let tasks = FakeTasks(Mutex::new(vec![]));
        let quotas = FakeQuotas(Mutex::new(HashMap::new()));
        let profiles = ProviderProfile::default_reference_profiles();
        let runner = PromptSpy {
            reply: SCOPED_REPLY.into(),
            prompts: Mutex::new(vec![]),
        };
        let images = MemImages {
            files: HashMap::from([("/drop/bug.png".to_string(), 5)]),
            ..MemImages::default()
        };
        let ctx = TriageUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            quotas: &quotas,
            triage_runner: &runner,
            attachments: &images,
            providers: &profiles,
            runtime_settings: &[],
        };

        let first = run_triage_turn(&ctx, &with_paths(&["/drop/bug.png"], None)).unwrap();
        assert_eq!(first.attachment_error, None);
        assert_eq!(first.task.attachments().len(), 1);
        assert_eq!(first.task.attachments()[0].file_name, "bug.png");
        assert!(runner.prompts.lock().unwrap()[0].contains("- /drop/bug.png"));
        assert_eq!(images.stored.lock().unwrap().len(), 1);
        let saved = tasks.find_by_id(first.task.id()).unwrap().unwrap();
        assert_eq!(saved.attachments().len(), 1);

        // Refining without new images rewrites the task but must not drop its image.
        let second = run_triage_turn(&ctx, &with_paths(&[], Some(first.task.id()))).unwrap();
        assert!(!second.created);
        assert_eq!(second.task.attachments().len(), 1);
        assert_eq!(
            tasks
                .find_by_id(first.task.id())
                .unwrap()
                .unwrap()
                .attachments()
                .len(),
            1
        );
    }

    #[test]
    fn rejects_a_bad_image_before_the_agent_runs() {
        let projects = kleiber_project();
        let tasks = FakeTasks(Mutex::new(vec![]));
        let quotas = FakeQuotas(Mutex::new(HashMap::new()));
        let profiles = ProviderProfile::default_reference_profiles();
        let runner = PromptSpy {
            reply: SCOPED_REPLY.into(),
            prompts: Mutex::new(vec![]),
        };
        let images = MemImages {
            files: HashMap::from([("/drop/notes.pdf".to_string(), 5)]),
            ..MemImages::default()
        };
        let ctx = TriageUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            quotas: &quotas,
            triage_runner: &runner,
            attachments: &images,
            providers: &profiles,
            runtime_settings: &[],
        };

        let err = run_triage_turn(&ctx, &with_paths(&["/drop/notes.pdf"], None)).unwrap_err();
        assert!(err.contains("not a supported image"));
        assert!(runner.prompts.lock().unwrap().is_empty());
        assert!(tasks.list_all().unwrap().is_empty());
    }

    #[test]
    fn keeps_the_task_and_reports_when_its_images_cannot_be_copied() {
        let projects = kleiber_project();
        let tasks = FakeTasks(Mutex::new(vec![]));
        let quotas = FakeQuotas(Mutex::new(HashMap::new()));
        let profiles = ProviderProfile::default_reference_profiles();
        let runner = PromptSpy {
            reply: SCOPED_REPLY.into(),
            prompts: Mutex::new(vec![]),
        };
        let images = MemImages {
            files: HashMap::from([("/drop/bug.png".to_string(), 5)]),
            fail_copy: true,
            ..MemImages::default()
        };
        let ctx = TriageUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            quotas: &quotas,
            triage_runner: &runner,
            attachments: &images,
            providers: &profiles,
            runtime_settings: &[],
        };

        let response = run_triage_turn(&ctx, &with_paths(&["/drop/bug.png"], None)).unwrap();
        assert!(response.attachment_error.unwrap().contains("disk full"));
        assert!(response.task.attachments().is_empty());
        assert_eq!(tasks.list_all().unwrap().len(), 1);
        assert!(images.stored.lock().unwrap().is_empty());
    }
}
