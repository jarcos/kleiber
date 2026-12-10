use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, WorktreeManager};
use crate::domain::worktree::{WorktreePlan, WorktreeStatus};
use crate::infrastructure::agents::executor::{
    ProcessExecutor, ProcessOutput, SystemProcessExecutor,
};

/// `git worktree` adapter keeping isolated task worktrees under `~/.kleiber/worktrees/`.
pub struct GitWorktreeManager {
    executor: Arc<dyn ProcessExecutor>,
    root: PathBuf,
}

impl GitWorktreeManager {
    pub fn system(root: PathBuf) -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor), root)
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>, root: PathBuf) -> Self {
        Self { executor, root }
    }

    fn git(&self, dir: &str, args: &[&str]) -> Result<ProcessOutput, String> {
        self.executor.execute(&AgentCommandSpec {
            program: "git".to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
            env: vec![],
            working_dir: dir.to_string(),
            command_preview: format!("git {}", args.join(" ")),
        })
    }

    fn git_ok(&self, dir: &str, args: &[&str]) -> Result<ProcessOutput, String> {
        let out = self.git(dir, args)?;
        if out.exit_code == 0 {
            Ok(out)
        } else {
            Err(format!(
                "git {} failed: {}",
                args.join(" "),
                out.stderr.trim()
            ))
        }
    }
}

impl WorktreeManager for GitWorktreeManager {
    fn ensure_worktree(&self, repo_path: &str, plan: &WorktreePlan) -> Result<String, String> {
        let path = self.root.join(&plan.relative_dir);
        let path_str = path.display().to_string();
        if path.join(".git").exists() {
            return Ok(path_str);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to prepare worktree directory: {e}"))?;
        }
        let branch_ref = format!("refs/heads/{}", plan.branch);
        let branch_exists = self
            .git(
                repo_path,
                &["rev-parse", "--verify", "--quiet", &branch_ref],
            )?
            .exit_code
            == 0;
        if branch_exists {
            self.git_ok(repo_path, &["worktree", "add", &path_str, &plan.branch])?;
        } else {
            self.git_ok(
                repo_path,
                &["worktree", "add", "-b", &plan.branch, &path_str, "HEAD"],
            )?;
        }
        Ok(path_str)
    }

    fn status(
        &self,
        repo_path: &str,
        worktree_path: &str,
        branch: &str,
    ) -> Result<WorktreeStatus, String> {
        let porcelain = self.git_ok(worktree_path, &["status", "--porcelain"])?;
        let range = format!("HEAD..{branch}");
        let ahead = self.git_ok(repo_path, &["rev-list", "--count", &range])?;
        Ok(WorktreeStatus {
            has_uncommitted_changes: !porcelain.stdout.trim().is_empty(),
            commits_ahead: ahead.stdout.trim().parse().unwrap_or(0),
        })
    }

    fn fast_forward(&self, repo_path: &str, branch: &str) -> Result<bool, String> {
        Ok(self
            .git(repo_path, &["merge", "--ff-only", "--quiet", branch])?
            .exit_code
            == 0)
    }

    fn remove(
        &self,
        repo_path: &str,
        worktree_path: &str,
        delete_branch: Option<&str>,
    ) -> Result<(), String> {
        self.git_ok(repo_path, &["worktree", "remove", worktree_path])?;
        if let Some(branch) = delete_branch {
            self.git_ok(repo_path, &["branch", "-d", branch])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use super::*;

    fn sh(dir: &Path, script: &str) {
        let status = Command::new("sh")
            .args(["-c", script])
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "Kleiber Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Kleiber Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .status()
            .unwrap();
        assert!(status.success(), "script failed: {script}");
    }

    fn temp_layout(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("kleiber-wt-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let repo = base.join("repo");
        let root = base.join("worktrees");
        fs::create_dir_all(&repo).unwrap();
        sh(
            &repo,
            "git init -q && echo base > README.md && git add . && git commit -qm init",
        );
        (base, repo, root)
    }

    #[test]
    fn creates_reuses_fast_forwards_and_removes_task_worktrees() {
        let (base, repo, root) = temp_layout("ff");
        let manager = GitWorktreeManager::system(root.clone());
        let repo_str = repo.display().to_string();
        let plan = WorktreePlan::for_task("p1", "t1");

        let path = manager.ensure_worktree(&repo_str, &plan).unwrap();
        assert_eq!(PathBuf::from(&path), root.join("p1/t1"));
        assert!(Path::new(&path).join("README.md").exists());
        // Idempotent: a retry reuses the same worktree.
        assert_eq!(manager.ensure_worktree(&repo_str, &plan).unwrap(), path);

        let clean = manager.status(&repo_str, &path, &plan.branch).unwrap();
        assert_eq!(clean, WorktreeStatus::default());

        sh(Path::new(&path), "echo work > feature.txt");
        let dirty = manager.status(&repo_str, &path, &plan.branch).unwrap();
        assert!(dirty.has_uncommitted_changes);

        sh(Path::new(&path), "git add . && git commit -qm feature");
        let ahead = manager.status(&repo_str, &path, &plan.branch).unwrap();
        assert_eq!(ahead.commits_ahead, 1);
        assert!(!ahead.has_uncommitted_changes);

        assert!(manager.fast_forward(&repo_str, &plan.branch).unwrap());
        assert!(repo.join("feature.txt").exists());
        manager
            .remove(&repo_str, &path, Some(&plan.branch))
            .unwrap();
        assert!(!Path::new(&path).exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn reports_impossible_fast_forwards_and_reattaches_existing_branches() {
        let (base, repo, root) = temp_layout("diverged");
        let manager = GitWorktreeManager::system(root);
        let repo_str = repo.display().to_string();
        let plan = WorktreePlan::for_task("p1", "t2");

        let path = manager.ensure_worktree(&repo_str, &plan).unwrap();
        sh(
            Path::new(&path),
            "echo a > a.txt && git add . && git commit -qm branch-work",
        );
        sh(
            &repo,
            "echo b > b.txt && git add . && git commit -qm main-work",
        );
        assert!(!manager.fast_forward(&repo_str, &plan.branch).unwrap());

        // Keep the branch as a handoff, then re-create the worktree from it.
        manager.remove(&repo_str, &path, None).unwrap();
        let again = manager.ensure_worktree(&repo_str, &plan).unwrap();
        assert!(Path::new(&again).join("a.txt").exists());

        // Errors from git surface with context.
        let err = manager
            .remove(&repo_str, "/definitely/not/a/worktree", None)
            .unwrap_err();
        assert!(err.contains("git worktree remove"));
        let _ = fs::remove_dir_all(base);
    }
}
