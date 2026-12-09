use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::application::ports::{
    AgentCommandSpec, DirectoryPicker, DirectoryState, WorkspaceProvisioner,
};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};
use crate::infrastructure::config::expand_user_path;

/// Filesystem and Git CLI adapter implementing `WorkspaceProvisioner`.
pub struct FsGitWorkspaceProvisioner {
    executor: Arc<dyn ProcessExecutor>,
}

impl FsGitWorkspaceProvisioner {
    pub fn system() -> Self {
        Self {
            executor: Arc::new(SystemProcessExecutor),
        }
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

impl WorkspaceProvisioner for FsGitWorkspaceProvisioner {
    fn inspect_directory(&self, path: &str) -> Result<DirectoryState, String> {
        let expanded = expand_user_path(path);
        if !expanded.exists() {
            return Ok(DirectoryState::Missing);
        }
        if !expanded.is_dir() {
            return Ok(DirectoryState::NotADirectory);
        }
        let mut entries = fs::read_dir(&expanded)
            .map_err(|e| format!("failed to inspect '{}': {e}", expanded.display()))?;
        if entries.next().is_some() {
            Ok(DirectoryState::NonEmptyDir)
        } else {
            Ok(DirectoryState::EmptyDir)
        }
    }

    fn is_git_repository(&self, path: &str) -> bool {
        expand_user_path(path).join(".git").exists()
    }

    fn create_directory(&self, path: &str) -> Result<(), String> {
        let expanded = expand_user_path(path);
        fs::create_dir_all(&expanded)
            .map_err(|e| format!("failed to create directory '{}': {e}", expanded.display()))
    }

    fn clone_repository(&self, url: &str, target_path: &str) -> Result<(), String> {
        let expanded = expand_user_path(target_path);
        let parent = expanded
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "failed to prepare parent directory '{}': {e}",
                parent.display()
            )
        })?;

        let target_str = expanded.display().to_string();
        let output = self.executor.execute(&AgentCommandSpec {
            program: "git".to_string(),
            args: vec![
                "clone".to_string(),
                "--".to_string(),
                url.to_string(),
                target_str.clone(),
            ],
            env: vec![("GIT_TERMINAL_PROMPT".to_string(), "0".to_string())],
            working_dir: parent.display().to_string(),
            command_preview: format!("git clone -- {url} {target_str}"),
        })?;

        if output.exit_code != 0 {
            let detail = output.stderr.trim();
            let fallback = output.stdout.trim();
            let reason = if !detail.is_empty() {
                detail
            } else if !fallback.is_empty() {
                fallback
            } else {
                "unknown git error"
            };
            return Err(format!("git clone failed: {reason}"));
        }

        Ok(())
    }

    fn init_git_repository(&self, path: &str) -> Result<(), String> {
        let expanded = expand_user_path(path);
        let output = self.executor.execute(&AgentCommandSpec {
            program: "git".to_string(),
            args: vec!["init".to_string()],
            env: vec![],
            working_dir: expanded.display().to_string(),
            command_preview: "git init".to_string(),
        })?;

        if output.exit_code != 0 {
            let detail = output.stderr.trim();
            let reason = if detail.is_empty() {
                "unknown git init error"
            } else {
                detail
            };
            return Err(format!("git init failed: {reason}"));
        }
        Ok(())
    }
}

/// Compacts a path under `home` to `~/...` so workspace paths stay portable across machines.
pub fn compact_user_path(raw_path: &str, home_dir: Option<&Path>) -> String {
    let trimmed = raw_path.trim().trim_end_matches('/');
    if let Some(home) = home_dir {
        let home_str = home.to_string_lossy();
        let home_clean = home_str.trim_end_matches('/');
        if trimmed == home_clean {
            return "~".to_string();
        }
        if let Some(rest) = trimmed.strip_prefix(home_clean) {
            if let Some(sub) = rest.strip_prefix('/') {
                return format!("~/{sub}");
            }
        }
    }
    if trimmed.is_empty() {
        "/".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Native OS directory picker backed by `osascript` on macOS.
pub struct OsDirectoryPicker {
    executor: Arc<dyn ProcessExecutor>,
}

impl OsDirectoryPicker {
    pub fn system() -> Self {
        Self {
            executor: Arc::new(SystemProcessExecutor),
        }
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

impl DirectoryPicker for OsDirectoryPicker {
    fn pick_directory(&self) -> Result<Option<String>, String> {
        let output = self.executor.execute(&AgentCommandSpec {
            program: "osascript".to_string(),
            args: vec![
                "-e".to_string(),
                "POSIX path of (choose folder with prompt \"Select workspace folder\")".to_string(),
            ],
            env: vec![],
            working_dir: std::env::temp_dir().display().to_string(),
            command_preview: "osascript -e 'choose folder'".to_string(),
        })?;

        if output.exit_code == 0 {
            let picked = output.stdout.trim();
            if picked.is_empty() {
                return Ok(None);
            }
            return Ok(Some(compact_user_path(picked, dirs::home_dir().as_deref())));
        }

        let stderr_lower = output.stderr.to_lowercase();
        if stderr_lower.contains("user canceled") || stderr_lower.contains("-128") {
            return Ok(None);
        }

        Err(format!(
            "failed to open folder picker: {}",
            output.stderr.trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct RecordingExecutor {
        specs: Mutex<Vec<AgentCommandSpec>>,
        response: Mutex<ProcessOutput>,
    }

    impl RecordingExecutor {
        fn ok(stdout: &str) -> Self {
            Self {
                specs: Mutex::new(vec![]),
                response: Mutex::new(ProcessOutput {
                    exit_code: 0,
                    stdout: stdout.into(),
                    stderr: String::new(),
                }),
            }
        }

        fn err(code: i32, stderr: &str) -> Self {
            Self {
                specs: Mutex::new(vec![]),
                response: Mutex::new(ProcessOutput {
                    exit_code: code,
                    stdout: String::new(),
                    stderr: stderr.into(),
                }),
            }
        }
    }

    impl ProcessExecutor for RecordingExecutor {
        fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            self.specs.lock().unwrap().push(spec.clone());
            Ok(self.response.lock().unwrap().clone())
        }
    }

    #[test]
    fn inspects_creates_and_detects_git_directories_on_disk() {
        let base = std::env::temp_dir().join(format!(
            "kleiber-provisioner-fs-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let provisioner = FsGitWorkspaceProvisioner::system();

        let target = base.join("workspace");
        let target_str = target.to_str().unwrap();
        assert_eq!(
            provisioner.inspect_directory(target_str).unwrap(),
            DirectoryState::Missing
        );
        assert!(!provisioner.is_git_repository(target_str));

        provisioner.create_directory(target_str).unwrap();
        assert_eq!(
            provisioner.inspect_directory(target_str).unwrap(),
            DirectoryState::EmptyDir
        );

        fs::write(target.join("README.md"), "# Hello\n").unwrap();
        assert_eq!(
            provisioner.inspect_directory(target_str).unwrap(),
            DirectoryState::NonEmptyDir
        );

        let file_path = target.join("README.md");
        assert_eq!(
            provisioner
                .inspect_directory(file_path.to_str().unwrap())
                .unwrap(),
            DirectoryState::NotADirectory
        );

        fs::create_dir_all(target.join(".git")).unwrap();
        assert!(provisioner.is_git_repository(target_str));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn clones_and_initializes_git_repositories_with_safe_arguments_and_error_handling() {
        let base = std::env::temp_dir().join(format!(
            "kleiber-provisioner-git-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let target = base.join("nested").join("backoffice");
        let target_str = target.to_str().unwrap();

        let ok_exec = Arc::new(RecordingExecutor::ok("Cloning into 'backoffice'..."));
        let provisioner = FsGitWorkspaceProvisioner::with_executor(ok_exec.clone());
        provisioner
            .clone_repository("https://github.com/org/Backoffice", target_str)
            .unwrap();
        assert!(base.join("nested").is_dir());

        {
            let recorded = ok_exec.specs.lock().unwrap();
            assert_eq!(recorded.len(), 1);
            assert_eq!(recorded[0].program, "git");
            assert_eq!(
                recorded[0].args,
                vec![
                    "clone",
                    "--",
                    "https://github.com/org/Backoffice",
                    target_str
                ]
            );
            assert!(recorded[0]
                .env
                .iter()
                .any(|(k, v)| k == "GIT_TERMINAL_PROMPT" && v == "0"));
        }

        provisioner.init_git_repository(target_str).unwrap();
        {
            let recorded = ok_exec.specs.lock().unwrap();
            assert_eq!(recorded[1].args, vec!["init"]);
        }

        let fail_exec = Arc::new(RecordingExecutor::err(128, "repository not found"));
        let failing = FsGitWorkspaceProvisioner::with_executor(fail_exec);
        let clone_err = failing
            .clone_repository("https://github.com/org/missing", target_str)
            .unwrap_err();
        assert!(clone_err.contains("repository not found"));

        let init_err = failing.init_git_repository(target_str).unwrap_err();
        assert!(init_err.contains("repository not found"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn compacts_user_paths_and_handles_directory_picker_outcomes() {
        let fake_home = Path::new("/var/tmp/fake-home");
        assert_eq!(
            compact_user_path("/var/tmp/fake-home/Projects/demo/", Some(fake_home)),
            "~/Projects/demo"
        );
        assert_eq!(
            compact_user_path("/var/tmp/fake-home", Some(fake_home)),
            "~"
        );
        assert_eq!(
            compact_user_path("/opt/workspaces/demo/", Some(fake_home)),
            "/opt/workspaces/demo"
        );
        assert_eq!(compact_user_path("/", Some(fake_home)), "/");

        let picked = OsDirectoryPicker::with_executor(Arc::new(RecordingExecutor::ok(
            "/tmp/selected-workspace/\n",
        )))
        .pick_directory()
        .unwrap();
        assert_eq!(picked.as_deref(), Some("/tmp/selected-workspace"));

        let cancelled = OsDirectoryPicker::with_executor(Arc::new(RecordingExecutor::err(
            1,
            "execution error: User canceled. (-128)",
        )))
        .pick_directory()
        .unwrap();
        assert_eq!(cancelled, None);

        let failed = OsDirectoryPicker::with_executor(Arc::new(RecordingExecutor::err(
            1,
            "osascript unavailable",
        )))
        .pick_directory()
        .unwrap_err();
        assert!(failed.contains("osascript unavailable"));
    }
}
