use serde::{Deserialize, Serialize};

use crate::application::ports::{ProjectRepository, WorktreeManager};
use crate::domain::session::SessionRecord;
use crate::domain::worktree::{WorktreeCleanupAction, WorktreeCleanupPolicy, WorktreePlan};

/// What happened to a session's isolated worktree when its task finished or was closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeRelease {
    pub worktree_path: String,
    pub branch: String,
    pub action: WorktreeCleanupAction,
    /// True when the branch was fast-forwarded into the main working tree.
    pub merged: bool,
    /// True when the worktree directory was removed.
    pub removed: bool,
    /// True when the branch was kept as a human handoff.
    pub branch_kept: bool,
    pub summary: String,
}

/// Releases the isolated worktree of `session` (if any) without ever losing work:
/// - open task or uncommitted changes: keep the worktree;
/// - nothing committed: remove the worktree and its branch;
/// - commits: fast-forward the main working tree, then remove; if a fast-forward is impossible,
///   remove only the directory and keep `kleiber/<task>` for a human to merge.
pub fn release_session_worktree(
    projects: &dyn ProjectRepository,
    worktrees: &dyn WorktreeManager,
    session: &SessionRecord,
    task_closed: bool,
) -> Result<Option<WorktreeRelease>, String> {
    let Some(worktree_path) = session.worktree_path.clone() else {
        return Ok(None);
    };
    let project = projects
        .find_by_id(&session.project_id)?
        .ok_or_else(|| format!("project '{}' does not exist", session.project_id))?;
    let repo = project.relative_path();
    let plan = WorktreePlan::for_task(&session.project_id, &session.task_id);

    let action = if task_closed {
        let status = worktrees.status(repo, &worktree_path, &plan.branch)?;
        WorktreeCleanupPolicy::decide(true, status)
    } else {
        WorktreeCleanupPolicy::decide(false, Default::default())
    };

    let (merged, removed, branch_kept, summary) = match &action {
        WorktreeCleanupAction::Keep { reason } => (false, false, true, reason.clone()),
        WorktreeCleanupAction::RemoveWorktreeAndBranch => {
            worktrees.remove(repo, &worktree_path, Some(&plan.branch))?;
            (
                false,
                true,
                false,
                format!(
                    "No commits on {}; worktree and branch removed.",
                    plan.branch
                ),
            )
        }
        WorktreeCleanupAction::FastForwardThenRemove => {
            if worktrees.fast_forward(repo, &plan.branch)? {
                worktrees.remove(repo, &worktree_path, Some(&plan.branch))?;
                (
                    true,
                    true,
                    false,
                    format!(
                        "{} fast-forwarded into the main working tree; worktree removed.",
                        plan.branch
                    ),
                )
            } else {
                worktrees.remove(repo, &worktree_path, None)?;
                (
                    false,
                    true,
                    true,
                    format!(
                        "Fast-forward impossible; branch {} kept for a human merge.",
                        plan.branch
                    ),
                )
            }
        }
    };

    Ok(Some(WorktreeRelease {
        worktree_path,
        branch: plan.branch,
        action,
        merged,
        removed,
        branch_kept,
        summary,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::routing::{ModelEffort, ProviderKind};
    use crate::domain::session::{ExecutionMode, SessionStatus};
    use crate::domain::worktree::WorktreeStatus;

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

    struct FakeWorktrees {
        status: WorktreeStatus,
        can_fast_forward: bool,
        calls: Mutex<Vec<String>>,
    }
    impl FakeWorktrees {
        fn new(dirty: bool, ahead: u32, can_fast_forward: bool) -> Self {
            Self {
                status: WorktreeStatus {
                    has_uncommitted_changes: dirty,
                    commits_ahead: ahead,
                },
                can_fast_forward,
                calls: Mutex::new(vec![]),
            }
        }
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }
    impl WorktreeManager for FakeWorktrees {
        fn ensure_worktree(&self, _: &str, _: &WorktreePlan) -> Result<String, String> {
            unreachable!()
        }
        fn status(&self, repo: &str, wt: &str, branch: &str) -> Result<WorktreeStatus, String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("status {repo} {wt} {branch}"));
            Ok(self.status)
        }
        fn fast_forward(&self, _: &str, branch: &str) -> Result<bool, String> {
            self.calls.lock().unwrap().push(format!("ff {branch}"));
            Ok(self.can_fast_forward)
        }
        fn remove(&self, _: &str, wt: &str, branch: Option<&str>) -> Result<(), String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("remove {wt} {}", branch.unwrap_or("-")));
            Ok(())
        }
    }

    fn projects() -> FakeProjects {
        FakeProjects(vec![Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Active,
        )
        .unwrap()])
    }

    fn session(worktree: Option<&str>) -> SessionRecord {
        SessionRecord {
            id: "s1".into(),
            project_id: "p1".into(),
            task_id: "t1".into(),
            provider_id: "claude-personal".into(),
            provider_name: "Claude Code".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "sonnet".into(),
            effort: ModelEffort::Medium,
            mode: ExecutionMode::Orchestrator,
            status: SessionStatus::Completed,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 0,
            rtk_enabled: false,
            log_path: "s1.jsonl".into(),
            tmux_session: None,
            command_preview: "claude".into(),
            started_at_unix: 1,
            finished_at_unix: Some(2),
            exit_code: Some(0),
            output_summary: String::new(),
            worktree_path: worktree.map(str::to_string),
        }
    }

    #[test]
    fn sessions_in_the_main_working_tree_have_nothing_to_release() {
        let wt = FakeWorktrees::new(false, 0, true);
        assert_eq!(
            release_session_worktree(&projects(), &wt, &session(None), true).unwrap(),
            None
        );
        assert!(wt.calls().is_empty());
    }

    #[test]
    fn fast_forwards_committed_work_and_removes_the_worktree_and_branch() {
        let wt = FakeWorktrees::new(false, 2, true);
        let release = release_session_worktree(&projects(), &wt, &session(Some("/wt/p1/t1")), true)
            .unwrap()
            .unwrap();
        assert!(release.merged && release.removed && !release.branch_kept);
        assert_eq!(release.branch, "kleiber/t1");
        assert_eq!(
            wt.calls(),
            vec![
                "status ~/Projects/kleiber /wt/p1/t1 kleiber/t1",
                "ff kleiber/t1",
                "remove /wt/p1/t1 kleiber/t1"
            ]
        );
    }

    #[test]
    fn keeps_the_branch_as_a_handoff_when_fast_forward_is_impossible() {
        let wt = FakeWorktrees::new(false, 1, false);
        let release = release_session_worktree(&projects(), &wt, &session(Some("/wt/p1/t1")), true)
            .unwrap()
            .unwrap();
        assert!(!release.merged && release.removed && release.branch_kept);
        assert!(release.summary.contains("kept for a human merge"));
        assert_eq!(wt.calls().last().unwrap(), "remove /wt/p1/t1 -");
    }

    #[test]
    fn removes_empty_worktrees_and_keeps_dirty_or_open_ones() {
        let empty = FakeWorktrees::new(false, 0, true);
        let release =
            release_session_worktree(&projects(), &empty, &session(Some("/wt/p1/t1")), true)
                .unwrap()
                .unwrap();
        assert_eq!(
            release.action,
            WorktreeCleanupAction::RemoveWorktreeAndBranch
        );
        assert_eq!(empty.calls().last().unwrap(), "remove /wt/p1/t1 kleiber/t1");

        let dirty = FakeWorktrees::new(true, 3, true);
        let kept = release_session_worktree(&projects(), &dirty, &session(Some("/wt/p1/t1")), true)
            .unwrap()
            .unwrap();
        assert!(!kept.removed && kept.branch_kept);
        assert_eq!(dirty.calls().len(), 1, "only status is queried");

        let open = FakeWorktrees::new(false, 3, true);
        let still_open =
            release_session_worktree(&projects(), &open, &session(Some("/wt/p1/t1")), false)
                .unwrap()
                .unwrap();
        assert!(matches!(
            still_open.action,
            WorktreeCleanupAction::Keep { .. }
        ));
        assert!(open.calls().is_empty());

        let mut orphan = session(Some("/wt/p9/t1"));
        orphan.project_id = "p9".into();
        assert!(release_session_worktree(&projects(), &open, &orphan, true).is_err());
    }
}
