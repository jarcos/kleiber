//! Manual task ordering.
//!
//! A task list is ordered by an explicit `position` stored per task. Positions only have to be
//! *comparable*: deleting a task or changing its status leaves gaps, which never break the order.
//! Reordering a group (the tasks of one project that share a status) reassigns the positions the
//! group already owns, so tasks outside the group keep exactly where they were.
//!
//! The deterministic God Mode engine does NOT use this order: unattended picking stays
//! priority → fair project spread → age (see `domain::god_mode`).

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReorderError {
    #[error("task '{id}' is not in this group")]
    UnknownTask { id: String },
    #[error("position {index} is out of range for a group of {len} task(s)")]
    OutOfRange { index: usize, len: usize },
}

/// Moves `task_id` so it ends up at `to_index` (0-based, in the resulting list).
pub fn move_task(
    ids: &[String],
    task_id: &str,
    to_index: usize,
) -> Result<Vec<String>, ReorderError> {
    let from =
        ids.iter()
            .position(|id| id == task_id)
            .ok_or_else(|| ReorderError::UnknownTask {
                id: task_id.to_string(),
            })?;
    if to_index >= ids.len() {
        return Err(ReorderError::OutOfRange {
            index: to_index,
            len: ids.len(),
        });
    }
    let mut next = ids.to_vec();
    let moved = next.remove(from);
    next.insert(to_index, moved);
    Ok(next)
}

/// Re-uses the group's current positions (ascending) for `ordered_ids`, in that order.
/// `positions` holds the positions the group owns, in any order, one per task.
pub fn assign_positions(positions: &[i64], ordered_ids: &[String]) -> Vec<(String, i64)> {
    let mut sorted = positions.to_vec();
    sorted.sort_unstable();
    ordered_ids.iter().cloned().zip(sorted).collect()
}

/// Position for a task appended after every existing one.
pub fn next_position(max_existing: Option<i64>) -> i64 {
    max_existing.map_or(0, |max| max + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn moves_a_task_down_to_the_last_position() {
        let result = move_task(&ids(&["a", "b", "c"]), "a", 2).unwrap();
        assert_eq!(result, ids(&["b", "c", "a"]));
    }

    #[test]
    fn moves_a_task_up_to_the_first_position() {
        let result = move_task(&ids(&["a", "b", "c"]), "c", 0).unwrap();
        assert_eq!(result, ids(&["c", "a", "b"]));
    }

    #[test]
    fn moving_to_the_same_index_changes_nothing() {
        let result = move_task(&ids(&["a", "b", "c"]), "b", 1).unwrap();
        assert_eq!(result, ids(&["a", "b", "c"]));
    }

    #[test]
    fn a_single_item_only_moves_onto_itself() {
        assert_eq!(move_task(&ids(&["a"]), "a", 0).unwrap(), ids(&["a"]));
        assert_eq!(
            move_task(&ids(&["a"]), "a", 1),
            Err(ReorderError::OutOfRange { index: 1, len: 1 })
        );
    }

    #[test]
    fn rejects_an_out_of_range_target() {
        assert_eq!(
            move_task(&ids(&["a", "b"]), "a", 2),
            Err(ReorderError::OutOfRange { index: 2, len: 2 })
        );
        assert_eq!(
            move_task(&[], "a", 0),
            Err(ReorderError::UnknownTask { id: "a".into() })
        );
    }

    #[test]
    fn rejects_a_task_outside_the_group() {
        assert_eq!(
            move_task(&ids(&["a", "b"]), "z", 0),
            Err(ReorderError::UnknownTask { id: "z".into() })
        );
    }

    #[test]
    fn reuses_the_groups_own_positions_even_with_gaps() {
        let assigned = assign_positions(&[7, 2, 40], &ids(&["c", "a", "b"]));
        assert_eq!(
            assigned,
            vec![("c".into(), 2), ("a".into(), 7), ("b".into(), 40)]
        );
    }

    #[test]
    fn appends_after_the_highest_position() {
        assert_eq!(next_position(None), 0);
        assert_eq!(next_position(Some(4)), 5);
    }
}
