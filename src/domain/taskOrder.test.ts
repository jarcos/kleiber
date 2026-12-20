import { describe, expect, it } from "vitest";
import type { Task } from "./portfolio";
import {
  describeEdge,
  describeMove,
  groupOf,
  groupPosition,
  moveWithinGroup,
} from "./taskOrder";

function task(id: string, project: string, status: Task["status"]): Task {
  return {
    id,
    project_id: project,
    external_code: null,
    title: id,
    description: "",
    status,
    priority: "medium",
    complexity: "light",
    verification_command: null,
    depends_on: [],
    blocked_by: null,
    attachments: [],
  };
}

const board = [
  task("t1", "p1", "todo"),
  task("d1", "p1", "done"),
  task("t2", "p1", "todo"),
  task("o1", "p2", "todo"),
  task("t3", "p1", "todo"),
];
const ids = (tasks: Task[]) => tasks.map((t) => t.id);

describe("manual task order (TypeScript)", () => {
  it("groups by project and status, in board order", () => {
    expect(ids(groupOf(board, "t2"))).toEqual(["t1", "t2", "t3"]);
    expect(ids(groupOf(board, "o1"))).toEqual(["o1"]);
    expect(groupOf(board, "ghost")).toEqual([]);
    expect(groupPosition(board, "t3")).toEqual({ index: 2, size: 3 });
    expect(groupPosition(board, "ghost")).toBeNull();
  });

  it("moves to the first and last place, keeping other groups in their slots", () => {
    expect(ids(moveWithinGroup(board, "t3", 0)!)).toEqual([
      "t3",
      "d1",
      "t1",
      "o1",
      "t2",
    ]);
    expect(ids(moveWithinGroup(board, "t1", 2)!)).toEqual([
      "t2",
      "d1",
      "t3",
      "o1",
      "t1",
    ]);
  });

  it("returns null when nothing would change", () => {
    expect(moveWithinGroup(board, "t2", 1)).toBeNull();
    expect(moveWithinGroup(board, "t2", 3)).toBeNull();
    expect(moveWithinGroup(board, "t2", -1)).toBeNull();
    expect(moveWithinGroup(board, "o1", 0)).toBeNull();
    expect(moveWithinGroup(board, "ghost", 0)).toBeNull();
  });

  it("does not mutate the input", () => {
    const before = ids(board);
    moveWithinGroup(board, "t3", 0);
    expect(ids(board)).toEqual(before);
  });

  it("describes moves for screen readers", () => {
    expect(describeMove("Build", { index: 0, size: 3 })).toBe(
      "Moved Build to position 1 of 3.",
    );
    expect(describeEdge("Build", "up")).toBe("Build is already first.");
    expect(describeEdge("Build", "down")).toBe("Build is already last.");
  });
});
