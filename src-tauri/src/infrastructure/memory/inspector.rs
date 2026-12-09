use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, WorkspaceInspector};
use crate::domain::memory::WorkspaceSnapshot;
use crate::domain::onboarding::classify_repository_stack;
use crate::domain::project::ProjectKind;
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};
use crate::infrastructure::config::expand_user_path;

/// Filesystem & Git workspace inspector gathering factual context to bootstrap `MEMORY.md`.
pub struct FsWorkspaceInspector {
    executor: Arc<dyn ProcessExecutor>,
}

impl FsWorkspaceInspector {
    pub fn system() -> Self {
        Self {
            executor: Arc::new(SystemProcessExecutor),
        }
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }

    fn extract_summary(base: &Path) -> Option<String> {
        for candidate in ["README.md", "AGENTS.md", "CLAUDE.md"] {
            let file = base.join(candidate);
            if let Ok(text) = fs::read_to_string(&file) {
                for raw in text.lines() {
                    let s = raw.trim();
                    if s.is_empty()
                        || s.starts_with('#')
                        || s.starts_with('<')
                        || s.starts_with('!')
                        || s.starts_with("---")
                        || s.starts_with('|')
                    {
                        continue;
                    }
                    let cleaned = s.trim_start_matches('>').trim();
                    if cleaned.len() >= 15 {
                        return Some(cleaned.chars().take(160).collect());
                    }
                }
            }
        }
        None
    }

    fn detect_gate(base: &Path) -> Option<String> {
        for candidate in [".gate", ".puerta"] {
            let file = base.join(candidate);
            if file.is_file() {
                if let Ok(text) = fs::read_to_string(&file) {
                    if let Some(line) = text
                        .lines()
                        .map(str::trim)
                        .find(|l| !l.is_empty() && !l.starts_with('#'))
                    {
                        return Some(line.to_string());
                    }
                }
                return Some(format!("sh {candidate}"));
            }
        }
        None
    }

    fn detect_pointers(base: &Path, kind: ProjectKind) -> Vec<String> {
        if kind == ProjectKind::GitRepository {
            let known = [
                "AGENTS.md",
                "CLAUDE.md",
                "README.md",
                ".gate",
                ".puerta",
                "FEATURES.json",
                "docs/TABLERO_TAREAS.md",
                "docs/project/decisions.md",
                "ROADMAP.md",
            ];
            return known
                .iter()
                .filter(|rel| base.join(rel).exists())
                .map(|rel| (*rel).to_string())
                .collect();
        }

        let Ok(entries) = fs::read_dir(base) else {
            return vec![];
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == "MEMORY.md" {
                    return None;
                }
                let suffix = if e.path().is_dir() { "/" } else { "" };
                Some(format!("{name}{suffix}"))
            })
            .collect();
        names.sort();
        names.truncate(8);
        names
    }

    fn collect_entries_for_analysis(base: &Path) -> (Vec<String>, Option<String>, bool) {
        let mut entries = Vec::new();
        let mut has_readme = false;

        if let Ok(read_dir) = fs::read_dir(base) {
            for entry in read_dir.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.eq_ignore_ascii_case("README.md") || name.eq_ignore_ascii_case("README") {
                    has_readme = true;
                }
                entries.push(name);
            }
        }
        entries.sort();

        for nested in ["src-tauri/Cargo.toml", "src-tauri/tauri.conf.json"] {
            if base.join(nested).exists() {
                entries.push(nested.to_string());
            }
        }

        let pkg_content = fs::read_to_string(base.join("package.json"))
            .ok()
            .map(|text| text.chars().take(65_536).collect());

        (entries, pkg_content, has_readme)
    }

    fn run_git(&self, working_dir: &str, args: &[&str]) -> Option<String> {
        let out = self
            .executor
            .execute(&AgentCommandSpec {
                program: "git".to_string(),
                args: args.iter().map(|s| (*s).to_string()).collect(),
                env: vec![],
                working_dir: working_dir.to_string(),
                command_preview: format!("git {}", args.join(" ")),
            })
            .ok()?;
        if out.exit_code == 0 {
            let trimmed = out.stdout.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        None
    }
}

impl WorkspaceInspector for FsWorkspaceInspector {
    fn inspect(&self, project_path: &str, kind: ProjectKind) -> WorkspaceSnapshot {
        let base = expand_user_path(project_path);
        if !base.is_dir() {
            return WorkspaceSnapshot::default();
        }

        let summary = Self::extract_summary(&base);
        let gate_command = Self::detect_gate(&base);
        let pointers = Self::detect_pointers(&base, kind);
        let (entries, pkg_content, has_readme) = Self::collect_entries_for_analysis(&base);
        let detected = classify_repository_stack(&entries, pkg_content.as_deref());

        let (git_branch, git_remote, recent_commits) = if base.join(".git").exists() {
            let branch = self.run_git(project_path, &["rev-parse", "--abbrev-ref", "HEAD"]);
            let remote = self.run_git(project_path, &["remote", "get-url", "origin"]);
            let commits = self
                .run_git(
                    project_path,
                    &[
                        "log",
                        "-n",
                        "5",
                        "--pretty=format:%h %ad %s",
                        "--date=short",
                    ],
                )
                .map(|raw| {
                    raw.lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(|l| l.chars().take(120).collect())
                        .collect()
                })
                .unwrap_or_default();
            (branch, remote, commits)
        } else {
            (None, None, vec![])
        };

        WorkspaceSnapshot {
            summary,
            git_branch,
            git_remote,
            gate_command,
            recent_commits,
            pointers,
            detected_stack: detected.stack,
            manifests: detected.manifests,
            has_readme,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct FakeGitExecutor;
    impl ProcessExecutor for FakeGitExecutor {
        fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            let stdout = match spec.args.first().map(String::as_str) {
                Some("rev-parse") => "main\n",
                Some("remote") => "git@github.com:org/demo.git\n",
                Some("log") => "a1b2c3d 2026-12-07 feat: init\n",
                _ => "",
            };
            Ok(ProcessOutput {
                exit_code: 0,
                stdout: stdout.into(),
                stderr: String::new(),
            })
        }
    }

    #[test]
    fn inspects_git_repository_and_non_code_workspace_directories() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-inspector-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("notes")).unwrap();
        fs::write(
            dir.join("README.md"),
            "# Demo\n\n> Local-first task orchestrator written in Rust.\n",
        )
        .unwrap();
        fs::write(dir.join(".gate"), "# check\nsh scripts/gate.sh\n").unwrap();
        fs::write(dir.join("AGENTS.md"), "# Contract\n").unwrap();
        fs::write(
            dir.join("package.json"),
            r#"{"dependencies":{"react":"^19.0.0"}}"#,
        )
        .unwrap();
        fs::write(dir.join("tsconfig.json"), "{}").unwrap();

        let inspector = FsWorkspaceInspector::with_executor(Arc::new(FakeGitExecutor));
        let git_snap = inspector.inspect(dir.to_str().unwrap(), ProjectKind::GitRepository);
        assert_eq!(
            git_snap.summary.as_deref(),
            Some("Local-first task orchestrator written in Rust.")
        );
        assert_eq!(git_snap.git_branch.as_deref(), Some("main"));
        assert_eq!(git_snap.gate_command.as_deref(), Some("sh scripts/gate.sh"));
        assert_eq!(git_snap.recent_commits.len(), 1);
        assert!(git_snap.pointers.iter().any(|p| p == "AGENTS.md"));
        assert!(git_snap.has_readme);
        assert!(git_snap.manifests.iter().any(|m| m == "package.json"));
        assert!(git_snap.detected_stack.iter().any(|s| s == "React"));
        assert!(git_snap.detected_stack.iter().any(|s| s == "TypeScript"));

        let docs_snap = inspector.inspect(dir.to_str().unwrap(), ProjectKind::NonCodeWorkspace);
        assert!(docs_snap.pointers.iter().any(|p| p == "notes/"));

        let missing = FsWorkspaceInspector::system()
            .inspect("/nonexistent/kleiber/path", ProjectKind::GitRepository);
        assert_eq!(missing, WorkspaceSnapshot::default());

        let _ = fs::remove_dir_all(&dir);
    }
}
