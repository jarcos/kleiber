import type { Task } from "./portfolio";

/**
 * Manual task order. Mirrors `domain/task_order.rs`: a "group" is the tasks of one project that
 * share a status, and a move only ever reshuffles the slots the group already occupies.
 * God Mode never reads this order; it keeps priority → fair project spread → age.
 */

export interface GroupPosition {
  /** 0-based place of the task among its group. */
  index: number;
  size: number;
}

function sameGroup(a: Task, b: Task): boolean {
  return a.project_id === b.project_id && a.status === b.status;
}

export function groupOf(tasks: Task[], taskId: string): Task[] {
  const task = tasks.find((t) => t.id === taskId);
  return task ? tasks.filter((t) => sameGroup(t, task)) : [];
}

export function groupPosition(
  tasks: Task[],
  taskId: string,
): GroupPosition | null {
  const group = groupOf(tasks, taskId);
  const index = group.findIndex((t) => t.id === taskId);
  return index < 0 ? null : { index, size: group.length };
}

/**
 * Returns `tasks` with `taskId` moved to `toIndex` inside its group, or `null` when nothing
 * would change (unknown task, same place, or a target outside the group).
 */
export function moveWithinGroup(
  tasks: Task[],
  taskId: string,
  toIndex: number,
): Task[] | null {
  const group = groupOf(tasks, taskId);
  const from = group.findIndex((t) => t.id === taskId);
  if (from < 0 || toIndex === from || toIndex < 0 || toIndex >= group.length) {
    return null;
  }
  const reordered = [...group];
  const [moved] = reordered.splice(from, 1);
  reordered.splice(toIndex, 0, moved!);

  const members = new Set(group.map((t) => t.id));
  let next = 0;
  return tasks.map((t) => (members.has(t.id) ? reordered[next++]! : t));
}

/** Screen-reader sentence for a completed move. */
export function describeMove(title: string, position: GroupPosition): string {
  return `Moved ${title} to position ${position.index + 1} of ${position.size}.`;
}

/** Screen-reader sentence when a keyboard move has nowhere to go. */
export function describeEdge(title: string, direction: "up" | "down"): string {
  return `${title} is already ${direction === "up" ? "first" : "last"}.`;
}
