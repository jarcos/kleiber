use serde::{Deserialize, Serialize};

/// Prefix of every branch Kleiber creates for an isolated task worktree.
pub const WORKTREE_BRANCH_PREFIX: &str = "kleiber/";

/// Deterministic location and branch of an isolated Git worktree for one task.
///
/// The directory is relative to Kleiber's worktree root (`~/.kleiber/worktrees/`), so the
/// domain never deals with absolute user paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreePlan {
    pub project_id: String,
    pub task_id: String,
    /// `<project-id>/<task-id>` relative to the worktree root.
    pub relative_dir: String,
    /// `kleiber/<task-id>`.
    pub branch: String,
}

impl WorktreePlan {
    pub fn for_task(project_id: &str, task_id: &str) -> Self {
        let project_segment = sanitize_segment(project_id);
        let task_segment = sanitize_segment(task_id);
        Self {
            project_id: project_id.to_string(),
            task_id: task_id.to_string(),
            relative_dir: format!("{project_segment}/{task_segment}"),
            branch: format!("{WORKTREE_BRANCH_PREFIX}{task_segment}"),
        }
    }
}

/// Keeps only characters that are safe in both a directory name and a Git ref segment.
fn sanitize_segment(raw: &str) -> String {
    let replaced: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let mut cleaned = replaced.trim_matches(|c| c == '.' || c == '-').to_string();
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", ".");
    }
    if cleaned.is_empty() {
        "task".to_string()
    } else {
        cleaned
    }
}

/// Observed state of a task worktree right before it is released.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeStatus {
    pub has_uncommitted_changes: bool,
    pub commits_ahead: u32,
}

/// What to do with a task worktree once its session ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "action")]
pub enum WorktreeCleanupAction {
    /// Keep the worktree on disk (open task, or uncommitted work that must not be lost).
    Keep { reason: String },
    /// Nothing was committed: remove the worktree and delete its branch.
    RemoveWorktreeAndBranch,
    /// Commits exist: fast-forward them into the main working tree, then remove.
    /// When a fast-forward is impossible the branch is kept as a human handoff.
    FastForwardThenRemove,
}

/// Pure policy deciding how to release an isolated worktree without ever losing work.
pub struct WorktreeCleanupPolicy;

impl WorktreeCleanupPolicy {
    pub fn decide(task_closed: bool, status: WorktreeStatus) -> WorktreeCleanupAction {
        if !task_closed {
            return WorktreeCleanupAction::Keep {
                reason:
                    "Task is still open; the worktree is kept for the next attempt or human review."
                        .to_string(),
            };
        }
        if status.has_uncommitted_changes {
            return WorktreeCleanupAction::Keep {
                reason: "Worktree has uncommitted changes; kept so no work is lost.".to_string(),
            };
        }
        if status.commits_ahead == 0 {
            WorktreeCleanupAction::RemoveWorktreeAndBranch
        } else {
            WorktreeCleanupAction::FastForwardThenRemove
        }
    }
}

/// Operator-facing note appended to the brief when a session runs inside an isolated worktree.
pub fn worktree_brief_note(plan: &WorktreePlan) -> String {
    format!(
        "## Isolated Git Worktree\n\
         - You run in an isolated worktree on branch `{branch}`. Uncommitted changes in the main working tree are not here.\n\
         - Commit your work on `{branch}`; do not switch branches. Kleiber fast-forwards it into the main working tree after the gate passes, or keeps the branch for a human handoff.\n",
        branch = plan.branch
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_worktree_dir_and_branch_per_task() {
        let plan = WorktreePlan::for_task("kleiber", "kleiber-t1796741818013");
        assert_eq!(plan.relative_dir, "kleiber/kleiber-t1796741818013");
        assert_eq!(plan.branch, "kleiber/kleiber-t1796741818013");
        assert_eq!(plan.project_id, "kleiber");
        assert_eq!(plan.task_id, "kleiber-t1796741818013");
    }

    #[test]
    fn sanitizes_unsafe_ids_into_valid_paths_and_refs() {
        let plan = WorktreePlan::for_task(" ../My Project ", "feat: x/y..z");
        assert_eq!(plan.relative_dir, "My-Project/feat--x-y.z");
        assert_eq!(plan.branch, "kleiber/feat--x-y.z");
        assert!(!plan.relative_dir.contains(".."));

        let empty = WorktreePlan::for_task("...", "  ");
        assert_eq!(empty.relative_dir, "task/task");
        assert_eq!(empty.branch, "kleiber/task");
    }

    #[test]
    fn keeps_worktrees_of_open_tasks_or_with_uncommitted_work() {
        let clean = WorktreeStatus {
            has_uncommitted_changes: false,
            commits_ahead: 3,
        };
        assert!(matches!(
            WorktreeCleanupPolicy::decide(false, clean),
            WorktreeCleanupAction::Keep { .. }
        ));

        let dirty = WorktreeStatus {
            has_uncommitted_changes: true,
            commits_ahead: 0,
        };
        let WorktreeCleanupAction::Keep { reason } = WorktreeCleanupPolicy::decide(true, dirty)
        else {
            panic!("dirty worktree must be kept");
        };
        assert!(reason.contains("uncommitted"));
    }

    #[test]
    fn removes_empty_worktrees_and_fast_forwards_committed_work() {
        assert_eq!(
            WorktreeCleanupPolicy::decide(
                true,
                WorktreeStatus {
                    has_uncommitted_changes: false,
                    commits_ahead: 0
                }
            ),
            WorktreeCleanupAction::RemoveWorktreeAndBranch
        );
        assert_eq!(
            WorktreeCleanupPolicy::decide(
                true,
                WorktreeStatus {
                    has_uncommitted_changes: false,
                    commits_ahead: 2
                }
            ),
            WorktreeCleanupAction::FastForwardThenRemove
        );
    }

    #[test]
    fn brief_note_names_the_dedicated_branch() {
        let note = worktree_brief_note(&WorktreePlan::for_task("p1", "t1"));
        assert!(note.contains("`kleiber/t1`"));
        assert!(note.contains("Isolated Git Worktree"));
    }
}
