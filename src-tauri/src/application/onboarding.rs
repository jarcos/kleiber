use crate::application::ports::{
    ConventionsStore, DirectoryPicker, DirectoryState, GitHostIdentity, MemoryStore,
    ProjectRepository, WorkspaceInspector, WorkspaceProvisioner,
};
use crate::domain::conventions::{
    infer_workflow, render_conventions, ConventionsProfile, WorkflowProfile, EXTERNAL_GIT_EXCLUDES,
};
use crate::domain::memory::MemoryDocument;
use crate::domain::onboarding::{
    allocate_unique_project_id, OnboardingMode, OnboardingProgressEvent, OnboardingReport,
    OnboardingRequest, OnboardingStage, OnboardingStepResult, OnboardingStepStatus,
    ValidatedOnboardingPlan, WorkspaceAnalysis,
};
use crate::domain::project::{FocusPolicy, Project, ProjectKind};

const TOTAL_ONBOARDING_STEPS: u8 = 5;

/// Dependencies injected into the workspace onboarding use case.
pub struct OnboardingUseCaseContext<'a> {
    pub projects: &'a dyn ProjectRepository,
    pub memory: &'a dyn MemoryStore,
    pub inspector: &'a dyn WorkspaceInspector,
    pub provisioner: &'a dyn WorkspaceProvisioner,
    pub conventions: &'a dyn ConventionsStore,
    pub identity: &'a dyn GitHostIdentity,
    /// Canonical `KLEIBER.md` template whose profile block is filled per project.
    pub conventions_template: &'a str,
    pub max_prioritized: usize,
}

/// Prompts the OS directory chooser through the injected narrow port.
pub fn pick_workspace_directory(picker: &dyn DirectoryPicker) -> Result<Option<String>, String> {
    picker.pick_directory()
}

/// Onboards a project/workspace (clone, local new, or existing local folder) without progress events.
pub fn onboard_workspace(
    ctx: &OnboardingUseCaseContext<'_>,
    request: OnboardingRequest,
) -> Result<OnboardingReport, String> {
    onboard_workspace_with_progress(ctx, request, |_| {})
}

/// Onboards a project/workspace while emitting structured progress updates at each stage.
pub fn onboard_workspace_with_progress<F>(
    ctx: &OnboardingUseCaseContext<'_>,
    request: OnboardingRequest,
    mut on_progress: F,
) -> Result<OnboardingReport, String>
where
    F: FnMut(OnboardingProgressEvent),
{
    let mut emit = |stage: OnboardingStage, step_index: u8, message: String| {
        on_progress(OnboardingProgressEvent {
            stage,
            message,
            step_index,
            total_steps: TOTAL_ONBOARDING_STEPS,
        });
    };

    emit(
        OnboardingStage::Validating,
        1,
        "Validating workspace settings and portfolio rules...".to_string(),
    );

    let plan = ValidatedOnboardingPlan::from_request(request).map_err(|e| e.to_string())?;
    let existing_projects = ctx.projects.list()?;
    let target_path = plan.target_path.as_str();

    if existing_projects
        .iter()
        .any(|p| p.relative_path().trim_end_matches('/') == target_path)
    {
        return Err(format!(
            "a workspace at '{target_path}' is already registered in Kleiber"
        ));
    }

    let project_id = match &plan.explicit_id {
        Some(explicit) => {
            if existing_projects.iter().any(|p| p.id() == explicit) {
                return Err(format!("project ID '{explicit}' already exists"));
            }
            explicit.clone()
        }
        None => {
            let ids: Vec<&str> = existing_projects.iter().map(Project::id).collect();
            allocate_unique_project_id(&plan.name, &ids)
        }
    };

    // Check focus policy BEFORE running expensive side effects like git clone or mkdir.
    let preview_kind = plan.preferred_kind.unwrap_or(ProjectKind::NonCodeWorkspace);
    let preview_project = Project::new(
        &project_id,
        &plan.name,
        target_path,
        preview_kind,
        plan.phase,
    )
    .map_err(|e| e.to_string())?;
    let mut preview_portfolio = existing_projects.clone();
    preview_portfolio.push(preview_project);
    FocusPolicy::new(ctx.max_prioritized)
        .validate_portfolio(&preview_portfolio)
        .map_err(|e| e.to_string())?;

    let mut steps = vec![OnboardingStepResult {
        stage: OnboardingStage::Validating,
        label: "Validate workspace settings".to_string(),
        status: OnboardingStepStatus::Completed,
        detail: format!("Validated '{}' at {}", plan.name, target_path),
    }];

    // Stage 2: Provision local directory / clone / git init.
    let (resolved_kind, is_git_repo, provision_detail) = match plan.mode {
        OnboardingMode::GitClone => {
            let repo_url = plan
                .repository_url
                .as_ref()
                .ok_or_else(|| "repository URL is required".to_string())?;
            emit(
                OnboardingStage::Provisioning,
                2,
                format!("Cloning {} into {}...", repo_url.as_str(), target_path),
            );
            match ctx.provisioner.inspect_directory(target_path)? {
                DirectoryState::Missing | DirectoryState::EmptyDir => {}
                DirectoryState::NonEmptyDir => {
                    return Err(format!(
                        "target directory '{target_path}' already exists and is not empty; choose a new folder or use 'Local Folder'"
                    ));
                }
                DirectoryState::NotADirectory => {
                    return Err(format!(
                        "target path '{target_path}' already exists and is a file"
                    ));
                }
            }
            ctx.provisioner
                .clone_repository(repo_url.as_str(), target_path)?;
            (
                ProjectKind::GitRepository,
                true,
                format!("Cloned {} into {}", repo_url.as_str(), target_path),
            )
        }
        OnboardingMode::LocalNew => {
            emit(
                OnboardingStage::Provisioning,
                2,
                format!("Creating local workspace folder at {target_path}..."),
            );
            match ctx.provisioner.inspect_directory(target_path)? {
                DirectoryState::Missing => {
                    ctx.provisioner.create_directory(target_path)?;
                }
                DirectoryState::EmptyDir => {}
                DirectoryState::NonEmptyDir => {
                    return Err(format!(
                        "target directory '{target_path}' already exists and is not empty; choose a new folder or use 'Local Folder'"
                    ));
                }
                DirectoryState::NotADirectory => {
                    return Err(format!(
                        "target path '{target_path}' already exists and is a file"
                    ));
                }
            }
            if plan.init_git {
                ctx.provisioner.init_git_repository(target_path)?;
                (
                    ProjectKind::GitRepository,
                    true,
                    format!("Created folder and initialized Git repository at {target_path}"),
                )
            } else {
                let kind = plan.preferred_kind.unwrap_or(ProjectKind::NonCodeWorkspace);
                let is_git = kind == ProjectKind::GitRepository;
                (
                    kind,
                    is_git,
                    format!("Created local workspace folder at {target_path}"),
                )
            }
        }
        OnboardingMode::LocalExisting => {
            emit(
                OnboardingStage::Provisioning,
                2,
                format!("Inspecting local folder {target_path}..."),
            );
            match ctx.provisioner.inspect_directory(target_path)? {
                DirectoryState::Missing => {
                    return Err(format!(
                        "local directory '{target_path}' does not exist; create it with 'New Local Workspace' or verify the path"
                    ));
                }
                DirectoryState::NotADirectory => {
                    return Err(format!(
                        "target path '{target_path}' is a file, not a directory"
                    ));
                }
                DirectoryState::EmptyDir | DirectoryState::NonEmptyDir => {}
            }
            let is_git = ctx.provisioner.is_git_repository(target_path);
            let kind = plan.preferred_kind.unwrap_or(if is_git {
                ProjectKind::GitRepository
            } else {
                ProjectKind::NonCodeWorkspace
            });
            (
                kind,
                is_git,
                format!("Connected existing local folder {target_path}"),
            )
        }
    };

    steps.push(OnboardingStepResult {
        stage: OnboardingStage::Provisioning,
        label: match plan.mode {
            OnboardingMode::GitClone => "Clone Git repository".to_string(),
            OnboardingMode::LocalNew => "Set up local directory".to_string(),
            OnboardingMode::LocalExisting => "Verify local directory".to_string(),
        },
        status: OnboardingStepStatus::Completed,
        detail: provision_detail,
    });

    // Stage 3: Analyze workspace structure, manifests, stack, Git metadata, and docs.
    emit(
        OnboardingStage::Analyzing,
        3,
        "Analyzing repository structure, manifests, and stack...".to_string(),
    );
    let snapshot = ctx.inspector.inspect(target_path, resolved_kind);
    let existing_memory = ctx.memory.read_memory(target_path)?;
    let has_memory_md = existing_memory.is_some();
    let has_agents_md = ctx.memory.has_agents_md(target_path);

    let analysis_detail = if snapshot.detected_stack.is_empty() {
        format!(
            "Detected {} ({} manifest(s))",
            if resolved_kind == ProjectKind::GitRepository {
                "Git repository"
            } else {
                "non-code workspace"
            },
            snapshot.manifests.len()
        )
    } else {
        format!("Detected stack: {}", snapshot.detected_stack.join(", "))
    };

    steps.push(OnboardingStepResult {
        stage: OnboardingStage::Analyzing,
        label: "Analyze repository structure".to_string(),
        status: OnboardingStepStatus::Completed,
        detail: analysis_detail,
    });

    let workflow = (resolved_kind == ProjectKind::GitRepository).then(|| {
        plan.workflow.unwrap_or_else(|| {
            let remote = plan
                .repository_url
                .as_ref()
                .map(|url| url.as_str().to_string())
                .or_else(|| snapshot.git_remote.clone());
            match remote {
                None => WorkflowProfile::Trunk,
                Some(remote) => infer_workflow(Some(&remote), &ctx.identity.own_owners()),
            }
        })
    });
    let conventions_content = render_conventions(
        ctx.conventions_template,
        &ConventionsProfile {
            kind: resolved_kind,
            workflow,
            gate_command: snapshot.gate_command.clone(),
            stack: snapshot.detected_stack.clone(),
        },
    )
    .map_err(|e| e.to_string())?;

    // Stage 4: Persist project in SQLite portfolio.
    emit(
        OnboardingStage::Persisting,
        4,
        "Saving workspace to Kleiber portfolio database...".to_string(),
    );
    let project = Project::new(
        project_id,
        plan.name,
        target_path,
        resolved_kind,
        plan.phase,
    )
    .map_err(|e| e.to_string())?;
    let mut final_portfolio = ctx.projects.list()?;
    final_portfolio.retain(|p| p.id() != project.id());
    final_portfolio.push(project.clone());
    FocusPolicy::new(ctx.max_prioritized)
        .validate_portfolio(&final_portfolio)
        .map_err(|e| e.to_string())?;
    ctx.projects.save(&project)?;

    steps.push(OnboardingStepResult {
        stage: OnboardingStage::Persisting,
        label: "Persist project in portfolio".to_string(),
        status: OnboardingStepStatus::Completed,
        detail: format!("Saved '{}' ({})", project.name(), project.id()),
    });

    // Stage 5: Optionally bootstrap initial MEMORY.md without clobbering existing files.
    let (memory_bootstrapped, final_has_memory_md) = if !plan.bootstrap_memory {
        steps.push(OnboardingStepResult {
            stage: OnboardingStage::Bootstrapping,
            label: "Bootstrap MEMORY.md".to_string(),
            status: OnboardingStepStatus::Skipped,
            detail: "Skipped by user preference".to_string(),
        });
        (false, has_memory_md)
    } else if has_memory_md {
        steps.push(OnboardingStepResult {
            stage: OnboardingStage::Bootstrapping,
            label: "Bootstrap MEMORY.md".to_string(),
            status: OnboardingStepStatus::Skipped,
            detail: "Preserved existing MEMORY.md in workspace".to_string(),
        });
        (false, true)
    } else {
        emit(
            OnboardingStage::Bootstrapping,
            5,
            "Bootstrapping initial MEMORY.md from repository analysis...".to_string(),
        );
        let doc = MemoryDocument::bootstrap_template(&project, &[], &snapshot);
        ctx.memory
            .save_memory(project.relative_path(), &doc.content)?;
        steps.push(OnboardingStepResult {
            stage: OnboardingStage::Bootstrapping,
            label: "Bootstrap MEMORY.md".to_string(),
            status: OnboardingStepStatus::Completed,
            detail: format!("Created MEMORY.md ({} lines)", doc.total_lines),
        });
        (true, true)
    };

    // Stage 5b: Write the profiled KLEIBER.md conventions without clobbering an existing one.
    let workflow_detail = match workflow {
        Some(profile) => format!("{} workflow", profile.label()),
        None => "non-code workspace".to_string(),
    };
    let conventions_written = if ctx.conventions.has_conventions(target_path) {
        steps.push(OnboardingStepResult {
            stage: OnboardingStage::Bootstrapping,
            label: "Write KLEIBER.md conventions".to_string(),
            status: OnboardingStepStatus::Skipped,
            detail: "Preserved existing KLEIBER.md in workspace".to_string(),
        });
        false
    } else {
        emit(
            OnboardingStage::Bootstrapping,
            5,
            format!("Writing KLEIBER.md conventions ({workflow_detail})..."),
        );
        ctx.conventions
            .write_conventions(target_path, &conventions_content)?;
        steps.push(OnboardingStepResult {
            stage: OnboardingStage::Bootstrapping,
            label: "Write KLEIBER.md conventions".to_string(),
            status: OnboardingStepStatus::Completed,
            detail: format!("Created KLEIBER.md ({workflow_detail})"),
        });
        true
    };
    if workflow == Some(WorkflowProfile::External) {
        ctx.conventions
            .exclude_from_git(target_path, EXTERNAL_GIT_EXCLUDES)?;
    }

    emit(
        OnboardingStage::Completed,
        TOTAL_ONBOARDING_STEPS,
        format!("Workspace '{}' is ready.", project.name()),
    );

    let analysis = WorkspaceAnalysis {
        detected_kind: resolved_kind,
        is_git_repo,
        summary: snapshot.summary,
        stack: snapshot.detected_stack,
        manifests: snapshot.manifests,
        git_branch: snapshot.git_branch,
        git_remote: snapshot
            .git_remote
            .or_else(|| plan.repository_url.map(|u| u.as_str().to_string())),
        gate_command: snapshot.gate_command,
        pointers: snapshot.pointers,
        has_readme: snapshot.has_readme,
        has_memory_md: final_has_memory_md,
        has_agents_md,
    };

    Ok(OnboardingReport {
        project,
        analysis,
        memory_bootstrapped,
        workflow,
        conventions_written,
        steps,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::domain::conventions::WorkflowProfile;
    use crate::domain::memory::WorkspaceSnapshot;
    use crate::domain::project::ProjectPhase;

    struct FakeProjectRepo(Mutex<Vec<Project>>);
    impl ProjectRepository for FakeProjectRepo {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id() == id)
                .cloned())
        }
        fn save(&self, project: &Project) -> Result<(), String> {
            let mut g = self.0.lock().unwrap();
            g.retain(|p| p.id() != project.id());
            g.push(project.clone());
            Ok(())
        }
    }

    struct FakeMemoryStore {
        files: Mutex<HashMap<String, String>>,
        agents_paths: Mutex<Vec<String>>,
    }
    impl FakeMemoryStore {
        fn new() -> Self {
            Self {
                files: Mutex::new(HashMap::new()),
                agents_paths: Mutex::new(vec![]),
            }
        }
    }
    impl MemoryStore for FakeMemoryStore {
        fn read_memory(&self, project_path: &str) -> Result<Option<String>, String> {
            Ok(self.files.lock().unwrap().get(project_path).cloned())
        }
        fn save_memory(&self, project_path: &str, content: &str) -> Result<(), String> {
            self.files
                .lock()
                .unwrap()
                .insert(project_path.to_string(), content.to_string());
            Ok(())
        }
        fn save_kanban_md(&self, project_path: &str, _: &str) -> Result<String, String> {
            Ok(format!("{project_path}/kanban.md"))
        }
        fn has_agents_md(&self, project_path: &str) -> bool {
            self.agents_paths
                .lock()
                .unwrap()
                .iter()
                .any(|p| p == project_path)
        }
    }

    struct FakeInspector(WorkspaceSnapshot);
    impl WorkspaceInspector for FakeInspector {
        fn inspect(&self, _: &str, _: ProjectKind) -> WorkspaceSnapshot {
            self.0.clone()
        }
    }

    const TEMPLATE: &str =
        "# KLEIBER.md\n<!-- kleiber:profile:start -->\n- placeholder\n<!-- kleiber:profile:end -->\n";

    #[derive(Default)]
    struct FakeConventions {
        existing: Mutex<Vec<String>>,
        written: Mutex<HashMap<String, String>>,
        excluded: Mutex<Vec<(String, Vec<String>)>>,
    }
    impl ConventionsStore for FakeConventions {
        fn read_conventions(&self, project_path: &str) -> Result<Option<String>, String> {
            Ok(self.written.lock().unwrap().get(project_path).cloned())
        }
        fn has_conventions(&self, project_path: &str) -> bool {
            self.existing
                .lock()
                .unwrap()
                .iter()
                .any(|p| p == project_path)
        }
        fn write_conventions(&self, project_path: &str, content: &str) -> Result<(), String> {
            self.written
                .lock()
                .unwrap()
                .insert(project_path.to_string(), content.to_string());
            Ok(())
        }
        fn exclude_from_git(&self, project_path: &str, patterns: &[&str]) -> Result<(), String> {
            self.excluded.lock().unwrap().push((
                project_path.to_string(),
                patterns.iter().map(|p| p.to_string()).collect(),
            ));
            Ok(())
        }
    }

    struct FakeIdentity {
        owners: Vec<String>,
        calls: Mutex<usize>,
    }
    impl FakeIdentity {
        fn owners(list: &[&str]) -> Self {
            Self {
                owners: list.iter().map(|o| o.to_string()).collect(),
                calls: Mutex::new(0),
            }
        }
    }
    impl GitHostIdentity for FakeIdentity {
        fn own_owners(&self) -> Vec<String> {
            *self.calls.lock().unwrap() += 1;
            self.owners.clone()
        }
    }

    struct FakeProvisioner {
        dir_state: Mutex<DirectoryState>,
        is_git: Mutex<bool>,
        clone_err: Mutex<Option<String>>,
        cloned: Mutex<Vec<(String, String)>>,
        created_dirs: Mutex<Vec<String>>,
        inited_dirs: Mutex<Vec<String>>,
    }
    impl FakeProvisioner {
        fn with_state(state: DirectoryState, is_git: bool) -> Self {
            Self {
                dir_state: Mutex::new(state),
                is_git: Mutex::new(is_git),
                clone_err: Mutex::new(None),
                cloned: Mutex::new(vec![]),
                created_dirs: Mutex::new(vec![]),
                inited_dirs: Mutex::new(vec![]),
            }
        }
    }
    impl WorkspaceProvisioner for FakeProvisioner {
        fn inspect_directory(&self, _: &str) -> Result<DirectoryState, String> {
            Ok(*self.dir_state.lock().unwrap())
        }
        fn is_git_repository(&self, _: &str) -> bool {
            *self.is_git.lock().unwrap()
        }
        fn create_directory(&self, path: &str) -> Result<(), String> {
            self.created_dirs.lock().unwrap().push(path.to_string());
            Ok(())
        }
        fn clone_repository(&self, url: &str, target_path: &str) -> Result<(), String> {
            if let Some(err) = self.clone_err.lock().unwrap().clone() {
                return Err(err);
            }
            self.cloned
                .lock()
                .unwrap()
                .push((url.to_string(), target_path.to_string()));
            Ok(())
        }
        fn init_git_repository(&self, path: &str) -> Result<(), String> {
            self.inited_dirs.lock().unwrap().push(path.to_string());
            Ok(())
        }
    }

    #[test]
    fn clones_git_repo_analyzes_structure_persists_project_and_bootstraps_memory() {
        let projects = FakeProjectRepo(Mutex::new(vec![]));
        let memory = FakeMemoryStore::new();
        memory
            .agents_paths
            .lock()
            .unwrap()
            .push("~/Projects/backoffice".into());
        let inspector = FakeInspector(WorkspaceSnapshot {
            summary: Some("Admin backoffice web application.".into()),
            git_branch: Some("main".into()),
            git_remote: Some("https://github.com/org/Backoffice".into()),
            gate_command: Some("sh .gate".into()),
            recent_commits: vec!["a1b2c3d 2026-12-08 feat: initial".into()],
            pointers: vec!["README.md".into(), "AGENTS.md".into()],
            detected_stack: vec!["TypeScript".into(), "React".into()],
            manifests: vec!["package.json".into(), "tsconfig.json".into()],
            has_readme: true,
        });
        let provisioner = FakeProvisioner::with_state(DirectoryState::Missing, true);
        let conventions = FakeConventions::default();
        let identity = FakeIdentity::owners(&["jarcos"]);
        let ctx = OnboardingUseCaseContext {
            projects: &projects,
            memory: &memory,
            inspector: &inspector,
            provisioner: &provisioner,
            conventions: &conventions,
            identity: &identity,
            conventions_template: TEMPLATE,
            max_prioritized: 3,
        };

        let mut progress_stages = Vec::new();
        let report = onboard_workspace_with_progress(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::GitClone,
                name: "Backoffice".into(),
                target_path: "~/Projects/backoffice".into(),
                repository_url: Some("https://github.com/org/Backoffice".into()),
                kind: None,
                init_git: false,
                phase: ProjectPhase::Prioritized,
                bootstrap_memory: true,
                workflow: None,
            },
            |ev| progress_stages.push(ev.stage),
        )
        .unwrap();

        assert_eq!(report.project.id(), "backoffice");
        assert_eq!(report.project.kind(), ProjectKind::GitRepository);
        assert_eq!(report.project.phase(), ProjectPhase::Prioritized);
        assert!(report.memory_bootstrapped);
        assert!(report.analysis.has_readme);
        assert!(report.analysis.has_agents_md);
        assert!(report.analysis.has_memory_md);
        assert_eq!(report.analysis.stack, vec!["TypeScript", "React"]);
        assert_eq!(report.steps.len(), 6);
        assert_eq!(report.workflow, Some(WorkflowProfile::External));
        assert!(report.conventions_written);
        assert_eq!(report.steps[5].status, OnboardingStepStatus::Completed);
        assert!(report.steps[5].detail.contains("external"));
        let kleiber_md = conventions.written.lock().unwrap()["~/Projects/backoffice"].clone();
        assert!(kleiber_md.contains("- **Workflow**: external"));
        assert!(kleiber_md.contains("Detected stack: TypeScript, React."));
        assert!(!kleiber_md.contains("placeholder"));
        assert_eq!(
            conventions.excluded.lock().unwrap().as_slice(),
            &[(
                "~/Projects/backoffice".to_string(),
                vec![
                    "KLEIBER.md".to_string(),
                    "MEMORY.md".to_string(),
                    ".claude/skills/".to_string()
                ]
            )]
        );
        assert_eq!(
            progress_stages,
            vec![
                OnboardingStage::Validating,
                OnboardingStage::Provisioning,
                OnboardingStage::Analyzing,
                OnboardingStage::Persisting,
                OnboardingStage::Bootstrapping,
                OnboardingStage::Bootstrapping,
                OnboardingStage::Completed,
            ]
        );
        assert_eq!(
            provisioner.cloned.lock().unwrap().as_slice(),
            &[(
                "https://github.com/org/Backoffice".to_string(),
                "~/Projects/backoffice".to_string()
            )]
        );
        let saved_memory = memory
            .read_memory("~/Projects/backoffice")
            .unwrap()
            .unwrap();
        assert!(saved_memory.contains("TypeScript · React"));
        assert_eq!(projects.list().unwrap().len(), 1);
    }

    #[test]
    fn enforces_focus_cap_duplicate_paths_id_collisions_and_directory_safety_before_cloning() {
        let existing = Project::new(
            "alpha",
            "Alpha",
            "~/Projects/alpha",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let projects = FakeProjectRepo(Mutex::new(vec![existing]));
        let memory = FakeMemoryStore::new();
        let inspector = FakeInspector(WorkspaceSnapshot::default());
        let provisioner = FakeProvisioner::with_state(DirectoryState::Missing, false);
        let conventions = FakeConventions::default();
        let identity = FakeIdentity::owners(&["jarcos"]);
        let ctx = OnboardingUseCaseContext {
            projects: &projects,
            memory: &memory,
            inspector: &inspector,
            provisioner: &provisioner,
            conventions: &conventions,
            identity: &identity,
            conventions_template: TEMPLATE,
            max_prioritized: 1,
        };

        // Focus cap blocks before any git clone occurs.
        let cap_err = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::GitClone,
                name: "Beta".into(),
                target_path: "~/Projects/beta".into(),
                repository_url: Some("https://github.com/org/beta".into()),
                kind: None,
                init_git: false,
                phase: ProjectPhase::Prioritized,
                bootstrap_memory: true,
                workflow: None,
            },
        )
        .unwrap_err();
        assert!(cap_err.contains("focus cap"));
        assert!(provisioner.cloned.lock().unwrap().is_empty());

        // Duplicate target path rejected.
        let dup_path = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "Alpha Copy".into(),
                target_path: "~/Projects/alpha/".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap_err();
        assert!(dup_path.contains("already registered"));

        // Explicit ID collision rejected.
        let dup_id = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: Some("alpha".into()),
                mode: OnboardingMode::LocalNew,
                name: "Other".into(),
                target_path: "~/Projects/other".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap_err();
        assert!(dup_id.contains("already exists"));

        // Non-empty directory blocks git clone.
        *provisioner.dir_state.lock().unwrap() = DirectoryState::NonEmptyDir;
        let non_empty = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::GitClone,
                name: "Beta".into(),
                target_path: "~/Projects/beta".into(),
                repository_url: Some("https://github.com/org/beta".into()),
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: true,
                workflow: None,
            },
        )
        .unwrap_err();
        assert!(non_empty.contains("not empty"));

        // File at target path blocks clone.
        *provisioner.dir_state.lock().unwrap() = DirectoryState::NotADirectory;
        let not_dir = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::GitClone,
                name: "Beta".into(),
                target_path: "~/Projects/beta".into(),
                repository_url: Some("https://github.com/org/beta".into()),
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: true,
                workflow: None,
            },
        )
        .unwrap_err();
        assert!(not_dir.contains("is a file"));

        // Clone failure propagates without persisting.
        *provisioner.dir_state.lock().unwrap() = DirectoryState::EmptyDir;
        *provisioner.clone_err.lock().unwrap() = Some("git clone failed: auth denied".into());
        let clone_fail = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::GitClone,
                name: "Beta".into(),
                target_path: "~/Projects/beta".into(),
                repository_url: Some("https://github.com/org/beta".into()),
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: true,
                workflow: None,
            },
        )
        .unwrap_err();
        assert!(clone_fail.contains("auth denied"));
        assert_eq!(projects.list().unwrap().len(), 1);
    }

    #[test]
    fn supports_local_new_with_and_without_git_and_local_existing_preserving_memory() {
        let projects = FakeProjectRepo(Mutex::new(vec![]));
        let memory = FakeMemoryStore::new();
        let inspector = FakeInspector(WorkspaceSnapshot::default());
        let provisioner = FakeProvisioner::with_state(DirectoryState::Missing, false);
        let conventions = FakeConventions::default();
        let identity = FakeIdentity::owners(&["jarcos"]);
        let ctx = OnboardingUseCaseContext {
            projects: &projects,
            memory: &memory,
            inspector: &inspector,
            provisioner: &provisioner,
            conventions: &conventions,
            identity: &identity,
            conventions_template: TEMPLATE,
            max_prioritized: 3,
        };

        // LocalNew with git init
        let new_git = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalNew,
                name: "Fresh Service".into(),
                target_path: "~/Projects/fresh-service".into(),
                repository_url: None,
                kind: None,
                init_git: true,
                phase: ProjectPhase::Active,
                bootstrap_memory: true,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(new_git.project.kind(), ProjectKind::GitRepository);
        assert!(new_git.memory_bootstrapped);
        assert_eq!(
            provisioner.created_dirs.lock().unwrap().as_slice(),
            &["~/Projects/fresh-service".to_string()]
        );
        assert_eq!(
            provisioner.inited_dirs.lock().unwrap().as_slice(),
            &["~/Projects/fresh-service".to_string()]
        );

        // LocalNew non-code without bootstrapping MEMORY.md, reusing empty dir
        *provisioner.dir_state.lock().unwrap() = DirectoryState::EmptyDir;
        let new_notes = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalNew,
                name: "Research Notes".into(),
                target_path: "~/Docs/research".into(),
                repository_url: None,
                kind: Some(ProjectKind::NonCodeWorkspace),
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(new_notes.project.kind(), ProjectKind::NonCodeWorkspace);
        assert!(!new_notes.memory_bootstrapped);
        assert_eq!(new_notes.steps[4].status, OnboardingStepStatus::Skipped);

        // LocalNew rejects non-empty dir & file
        *provisioner.dir_state.lock().unwrap() = DirectoryState::NonEmptyDir;
        assert!(onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalNew,
                name: "Conflict".into(),
                target_path: "~/Projects/conflict".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .is_err());
        *provisioner.dir_state.lock().unwrap() = DirectoryState::NotADirectory;
        assert!(onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalNew,
                name: "ConflictFile".into(),
                target_path: "~/Projects/conflict-file".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .is_err());

        // LocalExisting preserves pre-existing MEMORY.md and auto-detects git
        memory
            .save_memory("~/Projects/existing-repo", "# Custom MEMORY\n")
            .unwrap();
        *provisioner.dir_state.lock().unwrap() = DirectoryState::NonEmptyDir;
        *provisioner.is_git.lock().unwrap() = true;
        let existing = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "Existing Repo".into(),
                target_path: "~/Projects/existing-repo".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Active,
                bootstrap_memory: true,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(existing.project.kind(), ProjectKind::GitRepository);
        assert!(!existing.memory_bootstrapped);
        assert!(existing.analysis.has_memory_md);
        assert_eq!(existing.steps[4].status, OnboardingStepStatus::Skipped);
        assert_eq!(
            memory
                .read_memory("~/Projects/existing-repo")
                .unwrap()
                .as_deref(),
            Some("# Custom MEMORY\n")
        );

        // LocalExisting auto-detects non-code when not a git repo
        *provisioner.is_git.lock().unwrap() = false;
        let existing_docs = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "Existing Docs".into(),
                target_path: "~/Docs/existing".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(existing_docs.project.kind(), ProjectKind::NonCodeWorkspace);

        // LocalExisting errors on missing or file
        *provisioner.dir_state.lock().unwrap() = DirectoryState::Missing;
        assert!(onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "Missing".into(),
                target_path: "~/Projects/missing".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .is_err());

        *provisioner.dir_state.lock().unwrap() = DirectoryState::NotADirectory;
        assert!(onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "FilePath".into(),
                target_path: "~/Projects/file-path".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .is_err());
    }

    #[test]
    fn writes_trunk_conventions_for_own_and_local_repos_without_consulting_identity_needlessly() {
        let projects = FakeProjectRepo(Mutex::new(vec![]));
        let memory = FakeMemoryStore::new();
        let inspector = FakeInspector(WorkspaceSnapshot::default());
        let provisioner = FakeProvisioner::with_state(DirectoryState::Missing, false);
        let conventions = FakeConventions::default();
        let identity = FakeIdentity::owners(&["jarcos"]);
        let ctx = OnboardingUseCaseContext {
            projects: &projects,
            memory: &memory,
            inspector: &inspector,
            provisioner: &provisioner,
            conventions: &conventions,
            identity: &identity,
            conventions_template: TEMPLATE,
            max_prioritized: 3,
        };

        // Own GitHub repository: trunk, no excludes.
        let own = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::GitClone,
                name: "Own".into(),
                target_path: "~/Projects/own".into(),
                repository_url: Some("git@github.com:JArcos/own.git".into()),
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(own.workflow, Some(WorkflowProfile::Trunk));
        assert_eq!(*identity.calls.lock().unwrap(), 1);
        assert!(
            conventions.written.lock().unwrap()["~/Projects/own"].contains("- **Workflow**: trunk")
        );

        // New local repository: no remote, trunk without asking the Git host.
        let local = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalNew,
                name: "Local".into(),
                target_path: "~/Projects/local".into(),
                repository_url: None,
                kind: None,
                init_git: true,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(local.workflow, Some(WorkflowProfile::Trunk));

        // Explicit choice wins over inference and skips the identity lookup.
        let forced = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::GitClone,
                name: "Forced".into(),
                target_path: "~/Projects/forced".into(),
                repository_url: Some("https://github.com/someone/else".into()),
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: Some(WorkflowProfile::Trunk),
            },
        )
        .unwrap();
        assert_eq!(forced.workflow, Some(WorkflowProfile::Trunk));
        assert_eq!(*identity.calls.lock().unwrap(), 1);
        assert!(conventions.excluded.lock().unwrap().is_empty());
    }

    #[test]
    fn preserves_existing_conventions_and_handles_non_code_and_broken_templates() {
        let projects = FakeProjectRepo(Mutex::new(vec![]));
        let memory = FakeMemoryStore::new();
        let inspector = FakeInspector(WorkspaceSnapshot {
            git_remote: Some("https://github.com/ManuelSagorski/Backoffice".into()),
            ..WorkspaceSnapshot::default()
        });
        let provisioner = FakeProvisioner::with_state(DirectoryState::NonEmptyDir, true);
        let conventions = FakeConventions::default();
        conventions
            .existing
            .lock()
            .unwrap()
            .push("~/Projects/backoffice".into());
        let identity = FakeIdentity::owners(&["jarcos"]);
        let ctx = OnboardingUseCaseContext {
            projects: &projects,
            memory: &memory,
            inspector: &inspector,
            provisioner: &provisioner,
            conventions: &conventions,
            identity: &identity,
            conventions_template: TEMPLATE,
            max_prioritized: 3,
        };

        // Existing external checkout with its own KLEIBER.md: kept, but still excluded.
        let existing = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "Backoffice".into(),
                target_path: "~/Projects/backoffice".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(existing.workflow, Some(WorkflowProfile::External));
        assert!(!existing.conventions_written);
        assert_eq!(existing.steps[5].status, OnboardingStepStatus::Skipped);
        assert!(existing.steps[5]
            .detail
            .contains("Preserved existing KLEIBER.md"));
        assert!(conventions.written.lock().unwrap().is_empty());
        assert_eq!(conventions.excluded.lock().unwrap().len(), 1);

        // Non-code workspace: no workflow, no excludes, non-code profile.
        *provisioner.is_git.lock().unwrap() = false;
        let notes = onboard_workspace(
            &ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "Notes".into(),
                target_path: "~/Docs/notes".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap();
        assert_eq!(notes.workflow, None);
        assert!(notes.conventions_written);
        assert!(notes.steps[5].detail.contains("non-code"));
        assert!(conventions.written.lock().unwrap()["~/Docs/notes"]
            .contains("- **Kind**: non-code workspace"));
        assert_eq!(conventions.excluded.lock().unwrap().len(), 1);

        // A template without profile markers is a programming error surfaced to the user.
        let broken_ctx = OnboardingUseCaseContext {
            conventions_template: "# no markers\n",
            ..ctx
        };
        let err = onboard_workspace(
            &broken_ctx,
            OnboardingRequest {
                id: None,
                mode: OnboardingMode::LocalExisting,
                name: "Docs".into(),
                target_path: "~/Docs/other".into(),
                repository_url: None,
                kind: None,
                init_git: false,
                phase: ProjectPhase::Queue,
                bootstrap_memory: false,
                workflow: None,
            },
        )
        .unwrap_err();
        assert!(err.contains("profile markers"));
    }

    #[test]
    fn delegates_directory_picker_port() {
        struct StubPicker(Option<String>);
        impl DirectoryPicker for StubPicker {
            fn pick_directory(&self) -> Result<Option<String>, String> {
                Ok(self.0.clone())
            }
        }
        assert_eq!(
            pick_workspace_directory(&StubPicker(Some("~/Projects/demo".into()))).unwrap(),
            Some("~/Projects/demo".to_string())
        );
        assert_eq!(pick_workspace_directory(&StubPicker(None)).unwrap(), None);
    }
}
