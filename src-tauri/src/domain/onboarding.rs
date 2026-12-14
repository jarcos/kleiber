use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::conventions::WorkflowProfile;
use crate::domain::project::{Project, ProjectKind, ProjectPhase};

/// How a new project/workspace should be onboarded into Kleiber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnboardingMode {
    GitClone,
    LocalExisting,
    LocalNew,
}

/// Domain validation errors during workspace onboarding.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OnboardingError {
    #[error("project name cannot be empty")]
    EmptyName,
    #[error("target local path cannot be empty")]
    EmptyPath,
    #[error("invalid target local path: {0}")]
    InvalidTargetPath(String),
    #[error("repository URL is required when cloning a Git repository")]
    EmptyRepositoryUrl,
    #[error("invalid Git repository URL: {0}")]
    InvalidRepositoryUrl(String),
}

/// Validated remote Git repository URL (HTTPS, HTTP, SSH, git://, or SCP-like user@host:path).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitRemoteUrl(String);

impl GitRemoteUrl {
    pub fn parse(raw: &str) -> Result<Self, OnboardingError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(OnboardingError::EmptyRepositoryUrl);
        }
        if trimmed.starts_with('-') {
            return Err(OnboardingError::InvalidRepositoryUrl(
                "URL must not start with '-'".to_string(),
            ));
        }
        if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(OnboardingError::InvalidRepositoryUrl(
                "URL must not contain whitespace or control characters".to_string(),
            ));
        }

        if let Some(scheme_idx) = trimmed.find("://") {
            let scheme = &trimmed[..scheme_idx];
            if !matches!(scheme, "https" | "http" | "ssh" | "git") {
                return Err(OnboardingError::InvalidRepositoryUrl(format!(
                    "unsupported protocol '{scheme}://'; use https://, ssh://, git://, or git@host:owner/repo"
                )));
            }
            let rest = &trimmed[scheme_idx + 3..];
            let Some(slash_idx) = rest.find('/') else {
                return Err(OnboardingError::InvalidRepositoryUrl(
                    "URL must include host and repository path".to_string(),
                ));
            };
            let host = &rest[..slash_idx];
            let path = rest[slash_idx + 1..].trim_end_matches('/');
            if host.is_empty() || path.is_empty() {
                return Err(OnboardingError::InvalidRepositoryUrl(
                    "URL must include both host and repository path".to_string(),
                ));
            }
            return Ok(Self(trimmed.to_string()));
        }

        // SCP-like SSH syntax: user@host:owner/repo(.git)
        if let Some((user_host, path)) = trimmed.split_once(':') {
            if let Some((user, host)) = user_host.split_once('@') {
                let clean_path = path.trim_end_matches('/');
                if !user.is_empty() && !host.is_empty() && !clean_path.is_empty() {
                    return Ok(Self(trimmed.to_string()));
                }
            }
        }

        Err(OnboardingError::InvalidRepositoryUrl(
            "expected https://host/owner/repo or git@host:owner/repo.git".to_string(),
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn derive_repo_name(&self) -> Option<String> {
        let stripped = self.0.trim_end_matches('/');
        let tail = stripped.rsplit(['/', ':']).next()?;
        let without_git = tail.strip_suffix(".git").unwrap_or(tail).trim();
        if without_git.is_empty() {
            None
        } else {
            Some(without_git.to_string())
        }
    }
}

/// Validated local target path for a project/workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetWorkspacePath(String);

impl TargetWorkspacePath {
    pub fn parse(raw: &str) -> Result<Self, OnboardingError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(OnboardingError::EmptyPath);
        }
        if trimmed.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
            return Err(OnboardingError::InvalidTargetPath(
                "path contains invalid control characters".to_string(),
            ));
        }

        let normalized = trimmed.trim_end_matches('/');
        if normalized.is_empty() || matches!(normalized, "~" | "." | "..") {
            return Err(OnboardingError::InvalidTargetPath(
                "choose a dedicated project subdirectory rather than root or home".to_string(),
            ));
        }

        if normalized.split(['/', '\\']).any(|segment| segment == "..") {
            return Err(OnboardingError::InvalidTargetPath(
                "path must not contain '..' traversal segments".to_string(),
            ));
        }

        Ok(Self(normalized.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn derive_folder_name(&self) -> Option<String> {
        let tail = self.0.rsplit(['/', '\\']).next()?.trim();
        if tail.is_empty() || tail == "~" {
            None
        } else {
            Some(tail.to_string())
        }
    }
}

/// Pure request DTO validated before running workspace onboarding side effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub mode: OnboardingMode,
    pub name: String,
    pub target_path: String,
    #[serde(default)]
    pub repository_url: Option<String>,
    #[serde(default)]
    pub kind: Option<ProjectKind>,
    #[serde(default)]
    pub init_git: bool,
    #[serde(default = "default_phase")]
    pub phase: ProjectPhase,
    #[serde(default = "default_bootstrap_memory")]
    pub bootstrap_memory: bool,
    /// Workflow written to the project's `KLEIBER.md`; `None` lets Kleiber infer it.
    #[serde(default)]
    pub workflow: Option<WorkflowProfile>,
}

fn default_phase() -> ProjectPhase {
    ProjectPhase::Queue
}

fn default_bootstrap_memory() -> bool {
    true
}

/// Validated onboarding plan guaranteed to uphold domain invariants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedOnboardingPlan {
    pub explicit_id: Option<String>,
    pub mode: OnboardingMode,
    pub name: String,
    pub target_path: TargetWorkspacePath,
    pub repository_url: Option<GitRemoteUrl>,
    pub preferred_kind: Option<ProjectKind>,
    pub init_git: bool,
    pub phase: ProjectPhase,
    pub bootstrap_memory: bool,
    pub workflow: Option<WorkflowProfile>,
}

impl ValidatedOnboardingPlan {
    pub fn from_request(request: OnboardingRequest) -> Result<Self, OnboardingError> {
        let name = request.name.trim().to_string();
        if name.is_empty() {
            return Err(OnboardingError::EmptyName);
        }

        let target_path = TargetWorkspacePath::parse(&request.target_path)?;
        let explicit_id = request
            .id
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());

        let (repository_url, preferred_kind, init_git) = match request.mode {
            OnboardingMode::GitClone => {
                let raw_url = request.repository_url.as_deref().unwrap_or("");
                let parsed = GitRemoteUrl::parse(raw_url)?;
                (Some(parsed), Some(ProjectKind::GitRepository), false)
            }
            OnboardingMode::LocalNew => {
                let kind = if request.init_git {
                    Some(ProjectKind::GitRepository)
                } else {
                    request.kind
                };
                (None, kind, request.init_git)
            }
            OnboardingMode::LocalExisting => (None, request.kind, false),
        };

        Ok(Self {
            explicit_id,
            mode: request.mode,
            name,
            target_path,
            repository_url,
            preferred_kind,
            init_git,
            phase: request.phase,
            bootstrap_memory: request.bootstrap_memory,
            workflow: request.workflow,
        })
    }
}

/// Deterministic, URL-safe project ID slug generated from a display name.
pub fn slugify_project_id(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "workspace".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Picks a unique project ID from a name slug without colliding with existing IDs.
pub fn allocate_unique_project_id(name: &str, existing_ids: &[&str]) -> String {
    let base = slugify_project_id(name);
    let taken: HashSet<&str> = existing_ids.iter().copied().collect();
    if !taken.contains(base.as_str()) {
        return base;
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !taken.contains(candidate.as_str()) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Detected technology stack and manifest files discovered in a repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedManifests {
    pub manifests: Vec<String>,
    pub stack: Vec<String>,
}

fn push_unique(target: &mut Vec<String>, item: impl Into<String>) {
    let value = item.into();
    if !target.iter().any(|existing| existing == &value) {
        target.push(value);
    }
}

/// Pure classifier inferring repository stack & manifest files from filenames and optional `package.json`.
pub fn classify_repository_stack(
    entries: &[String],
    package_json_content: Option<&str>,
) -> DetectedManifests {
    let mut manifests = Vec::new();
    let mut stack = Vec::new();
    let lower_entries: Vec<(&str, String)> = entries
        .iter()
        .map(|entry| (entry.as_str(), entry.to_lowercase()))
        .collect();

    let has = |needle: &str| lower_entries.iter().any(|(_, l)| l == needle);
    let has_prefix = |prefix: &str| lower_entries.iter().any(|(_, l)| l.starts_with(prefix));
    let has_suffix = |suffix: &str| lower_entries.iter().any(|(_, l)| l.ends_with(suffix));

    const KNOWN_MANIFESTS: &[&str] = &[
        "package.json",
        "tsconfig.json",
        "Cargo.toml",
        "src-tauri/Cargo.toml",
        "src-tauri/tauri.conf.json",
        "pyproject.toml",
        "requirements.txt",
        "setup.py",
        "go.mod",
        "Package.swift",
        "composer.json",
        "Gemfile",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "pubspec.yaml",
        "Dockerfile",
        "docker-compose.yml",
        "compose.yml",
        "Makefile",
    ];

    for (orig, lower) in &lower_entries {
        if KNOWN_MANIFESTS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(orig))
            || lower.ends_with(".csproj")
            || lower.ends_with(".sln")
        {
            push_unique(&mut manifests, *orig);
        }
    }

    if has("cargo.toml") || has("src-tauri/cargo.toml") {
        push_unique(&mut stack, "Rust");
    }
    if has("src-tauri/tauri.conf.json") {
        push_unique(&mut stack, "Tauri");
    }
    if has("tsconfig.json") {
        push_unique(&mut stack, "TypeScript");
    } else if has("package.json") {
        push_unique(&mut stack, "JavaScript / Node.js");
    }
    if has_prefix("next.config.") {
        push_unique(&mut stack, "Next.js");
    }
    if has_prefix("nuxt.config.") {
        push_unique(&mut stack, "Nuxt");
    }
    if has_prefix("vite.config.") {
        push_unique(&mut stack, "Vite");
    }
    if has_prefix("svelte.config.") {
        push_unique(&mut stack, "Svelte");
    }
    if has_prefix("astro.config.") {
        push_unique(&mut stack, "Astro");
    }
    if has("angular.json") {
        push_unique(&mut stack, "Angular");
    }

    if let Some(pkg_raw) = package_json_content {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(pkg_raw) {
            let has_dep = |dep: &str| {
                json.get("dependencies").and_then(|d| d.get(dep)).is_some()
                    || json
                        .get("devDependencies")
                        .and_then(|d| d.get(dep))
                        .is_some()
            };
            let dep_tags = [
                ("next", "Next.js"),
                ("react", "React"),
                ("vue", "Vue"),
                ("svelte", "Svelte"),
                ("@angular/core", "Angular"),
                ("vite", "Vite"),
                ("tailwindcss", "Tailwind CSS"),
                ("express", "Express"),
                ("@nestjs/core", "NestJS"),
                ("prisma", "Prisma"),
                ("typescript", "TypeScript"),
                ("vitest", "Vitest"),
                ("jest", "Jest"),
            ];
            for (dep, label) in dep_tags {
                if has_dep(dep) {
                    push_unique(&mut stack, label);
                }
            }
        }
    }

    if has("pyproject.toml") || has("requirements.txt") || has("setup.py") {
        push_unique(&mut stack, "Python");
    }
    if has("go.mod") {
        push_unique(&mut stack, "Go");
    }
    if has("package.swift") {
        push_unique(&mut stack, "Swift");
    }
    if has("composer.json") {
        push_unique(&mut stack, "PHP");
        if has("artisan") {
            push_unique(&mut stack, "Laravel");
        }
    }
    if has("gemfile") {
        push_unique(&mut stack, "Ruby");
    }
    if has("pom.xml") || has("build.gradle") || has("build.gradle.kts") {
        push_unique(&mut stack, "Java / JVM");
    }
    if has("pubspec.yaml") {
        push_unique(&mut stack, "Flutter / Dart");
    }
    if has_suffix(".csproj") || has_suffix(".sln") {
        push_unique(&mut stack, ".NET / C#");
    }
    if has("dockerfile") || has("docker-compose.yml") || has("compose.yml") {
        push_unique(&mut stack, "Docker");
    }

    DetectedManifests { manifests, stack }
}

/// Ordered stages of the onboarding workflow (emitted to UI as live progress).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnboardingStage {
    Validating,
    Provisioning,
    Analyzing,
    Persisting,
    Bootstrapping,
    Completed,
}

/// Live progress update emitted while onboarding executes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingProgressEvent {
    pub stage: OnboardingStage,
    pub message: String,
    pub step_index: u8,
    pub total_steps: u8,
}

/// Outcome status of an individual onboarding step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnboardingStepStatus {
    Completed,
    Skipped,
}

/// Summary of one completed or skipped step in the onboarding report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingStepResult {
    pub stage: OnboardingStage,
    pub label: String,
    pub status: OnboardingStepStatus,
    pub detail: String,
}

/// Rich repository analysis summary produced during onboarding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceAnalysis {
    pub detected_kind: ProjectKind,
    pub is_git_repo: bool,
    pub summary: Option<String>,
    pub stack: Vec<String>,
    pub manifests: Vec<String>,
    pub git_branch: Option<String>,
    pub git_remote: Option<String>,
    pub gate_command: Option<String>,
    pub pointers: Vec<String>,
    pub has_readme: bool,
    pub has_memory_md: bool,
    pub has_agents_md: bool,
}

/// End-to-end result of onboarding a new project/workspace into Kleiber.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingReport {
    pub project: Project,
    pub analysis: WorkspaceAnalysis,
    pub memory_bootstrapped: bool,
    /// Workflow recorded in `KLEIBER.md` (`None` for non-code workspaces).
    #[serde(default)]
    pub workflow: Option<WorkflowProfile>,
    /// Whether onboarding wrote a fresh `KLEIBER.md` (an existing one is never overwritten).
    #[serde(default)]
    pub conventions_written: bool,
    pub steps: Vec<OnboardingStepResult>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_remote_git_urls_and_derives_repository_name() {
        let https = GitRemoteUrl::parse("https://github.com/org/Backoffice").unwrap();
        assert_eq!(https.as_str(), "https://github.com/org/Backoffice");
        assert_eq!(https.derive_repo_name().as_deref(), Some("Backoffice"));

        let https_git = GitRemoteUrl::parse("  https://github.com/org/backoffice.git/  ").unwrap();
        assert_eq!(https_git.derive_repo_name().as_deref(), Some("backoffice"));

        let scp = GitRemoteUrl::parse("git@github.com:jarcos/kleiber.git").unwrap();
        assert_eq!(scp.derive_repo_name().as_deref(), Some("kleiber"));

        let ssh = GitRemoteUrl::parse("ssh://git@gitlab.com/team/service.git").unwrap();
        assert_eq!(ssh.derive_repo_name().as_deref(), Some("service"));

        assert_eq!(
            GitRemoteUrl::parse("   "),
            Err(OnboardingError::EmptyRepositoryUrl)
        );
        assert!(matches!(
            GitRemoteUrl::parse("--upload-pack=evil"),
            Err(OnboardingError::InvalidRepositoryUrl(_))
        ));
        assert!(matches!(
            GitRemoteUrl::parse("not a valid url"),
            Err(OnboardingError::InvalidRepositoryUrl(_))
        ));
        assert!(matches!(
            GitRemoteUrl::parse("https://github.com/"),
            Err(OnboardingError::InvalidRepositoryUrl(_))
        ));
        assert!(matches!(
            GitRemoteUrl::parse("https://github.com"),
            Err(OnboardingError::InvalidRepositoryUrl(_))
        ));
        assert!(matches!(
            GitRemoteUrl::parse("ftp://example.com/repo.git"),
            Err(OnboardingError::InvalidRepositoryUrl(_))
        ));
        assert!(matches!(
            GitRemoteUrl::parse("just-a-hostname"),
            Err(OnboardingError::InvalidRepositoryUrl(_))
        ));
    }

    #[test]
    fn validates_target_workspace_paths_and_rejects_unsafe_paths() {
        let tilde = TargetWorkspacePath::parse("  ~/Projects/backoffice/  ").unwrap();
        assert_eq!(tilde.as_str(), "~/Projects/backoffice");
        assert_eq!(tilde.derive_folder_name().as_deref(), Some("backoffice"));

        let abs = TargetWorkspacePath::parse("/tmp/workspaces/demo").unwrap();
        assert_eq!(abs.as_str(), "/tmp/workspaces/demo");
        assert_eq!(abs.derive_folder_name().as_deref(), Some("demo"));

        assert_eq!(
            TargetWorkspacePath::parse("   "),
            Err(OnboardingError::EmptyPath)
        );
        for bad in [
            "/",
            "~",
            "~/",
            ".",
            "..",
            "~/Projects/../secret",
            "bad\0path",
            "bad\npath",
        ] {
            assert!(
                matches!(
                    TargetWorkspacePath::parse(bad),
                    Err(OnboardingError::InvalidTargetPath(_))
                ),
                "expected '{bad}' to fail"
            );
        }
    }

    #[test]
    fn validates_onboarding_plan_and_allocates_unique_project_ids() {
        let plan = ValidatedOnboardingPlan::from_request(OnboardingRequest {
            id: None,
            mode: OnboardingMode::GitClone,
            name: "  Backoffice  ".into(),
            target_path: "~/Projects/backoffice".into(),
            repository_url: Some("https://github.com/org/Backoffice".into()),
            kind: Some(ProjectKind::NonCodeWorkspace),
            init_git: false,
            phase: ProjectPhase::Active,
            bootstrap_memory: true,
            workflow: Some(WorkflowProfile::External),
        })
        .unwrap();

        assert_eq!(plan.name, "Backoffice");
        assert_eq!(plan.workflow, Some(WorkflowProfile::External));
        assert_eq!(plan.preferred_kind, Some(ProjectKind::GitRepository));
        assert_eq!(
            plan.repository_url.as_ref().map(GitRemoteUrl::as_str),
            Some("https://github.com/org/Backoffice")
        );

        let local_new_git = ValidatedOnboardingPlan::from_request(OnboardingRequest {
            id: Some(" custom-id ".into()),
            mode: OnboardingMode::LocalNew,
            name: "New Repo".into(),
            target_path: "~/Projects/new-repo".into(),
            repository_url: None,
            kind: None,
            init_git: true,
            phase: ProjectPhase::Queue,
            bootstrap_memory: false,
            workflow: None,
        })
        .unwrap();
        assert_eq!(local_new_git.explicit_id.as_deref(), Some("custom-id"));
        assert_eq!(
            local_new_git.preferred_kind,
            Some(ProjectKind::GitRepository)
        );

        let local_existing = ValidatedOnboardingPlan::from_request(OnboardingRequest {
            id: None,
            mode: OnboardingMode::LocalExisting,
            name: "Existing".into(),
            target_path: "~/Projects/existing".into(),
            repository_url: None,
            kind: None,
            init_git: false,
            phase: ProjectPhase::Queue,
            bootstrap_memory: true,
            workflow: None,
        })
        .unwrap();
        assert_eq!(local_existing.preferred_kind, None);

        let missing_url = ValidatedOnboardingPlan::from_request(OnboardingRequest {
            id: None,
            mode: OnboardingMode::GitClone,
            name: "Backoffice".into(),
            target_path: "~/Projects/backoffice".into(),
            repository_url: None,
            kind: None,
            init_git: false,
            phase: ProjectPhase::Queue,
            bootstrap_memory: true,
            workflow: None,
        });
        assert_eq!(missing_url, Err(OnboardingError::EmptyRepositoryUrl));

        let empty_name = ValidatedOnboardingPlan::from_request(OnboardingRequest {
            id: None,
            mode: OnboardingMode::LocalNew,
            name: "   ".into(),
            target_path: "~/Projects/new-app".into(),
            repository_url: None,
            kind: None,
            init_git: true,
            phase: ProjectPhase::Queue,
            bootstrap_memory: true,
            workflow: None,
        });
        assert_eq!(empty_name, Err(OnboardingError::EmptyName));

        assert_eq!(slugify_project_id("My Cool App!"), "my-cool-app");
        assert_eq!(slugify_project_id("!!!"), "workspace");
        assert_eq!(
            allocate_unique_project_id("Backoffice", &["other"]),
            "backoffice"
        );
        assert_eq!(
            allocate_unique_project_id("Backoffice", &["backoffice", "backoffice-2"]),
            "backoffice-3"
        );
    }

    #[test]
    fn classifies_repository_stack_and_manifests_from_entries_and_package_json() {
        let entries = vec![
            "package.json".into(),
            "tsconfig.json".into(),
            "vite.config.ts".into(),
            "src-tauri/Cargo.toml".into(),
            "src-tauri/tauri.conf.json".into(),
            "Dockerfile".into(),
        ];
        let pkg = r#"{
            "dependencies": { "react": "^19.0.0" },
            "devDependencies": { "tailwindcss": "^4.0.0", "vitest": "^3.0.0" }
        }"#;

        let detected = classify_repository_stack(&entries, Some(pkg));
        assert!(detected.manifests.contains(&"package.json".to_string()));
        assert!(detected
            .manifests
            .contains(&"src-tauri/Cargo.toml".to_string()));
        assert!(detected.manifests.contains(&"Dockerfile".to_string()));
        assert!(detected.stack.contains(&"TypeScript".to_string()));
        assert!(detected.stack.contains(&"React".to_string()));
        assert!(detected.stack.contains(&"Vite".to_string()));
        assert!(detected.stack.contains(&"Tailwind CSS".to_string()));
        assert!(detected.stack.contains(&"Rust".to_string()));
        assert!(detected.stack.contains(&"Tauri".to_string()));
        assert!(detected.stack.contains(&"Docker".to_string()));

        let py_go = classify_repository_stack(
            &[
                "pyproject.toml".into(),
                "go.mod".into(),
                "composer.json".into(),
                "artisan".into(),
                "Gemfile".into(),
                "Package.swift".into(),
                "pom.xml".into(),
                "pubspec.yaml".into(),
                "App.csproj".into(),
                "Makefile".into(),
                "next.config.mjs".into(),
                "nuxt.config.ts".into(),
                "svelte.config.js".into(),
                "astro.config.mjs".into(),
                "angular.json".into(),
            ],
            None,
        );
        assert!(py_go.stack.contains(&"Python".to_string()));
        assert!(py_go.stack.contains(&"Go".to_string()));
        assert!(py_go.stack.contains(&"PHP".to_string()));
        assert!(py_go.stack.contains(&"Laravel".to_string()));
        assert!(py_go.stack.contains(&"Ruby".to_string()));
        assert!(py_go.stack.contains(&"Swift".to_string()));
        assert!(py_go.stack.contains(&"Java / JVM".to_string()));
        assert!(py_go.stack.contains(&"Flutter / Dart".to_string()));
        assert!(py_go.stack.contains(&".NET / C#".to_string()));
        assert!(py_go.stack.contains(&"Next.js".to_string()));
        assert!(py_go.stack.contains(&"Nuxt".to_string()));
        assert!(py_go.stack.contains(&"Svelte".to_string()));
        assert!(py_go.stack.contains(&"Astro".to_string()));
        assert!(py_go.stack.contains(&"Angular".to_string()));

        let plain_js = classify_repository_stack(&["package.json".into()], None);
        assert_eq!(plain_js.stack, vec!["JavaScript / Node.js".to_string()]);
    }
}
