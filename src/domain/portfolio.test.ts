import { describe, expect, it } from "vitest";
import {
  computeCockpitSummary,
  groupTasksByColumn,
  phaseLabel,
  priorityLabel,
  projectKindLabel,
  type Project,
  type Task,
} from "./portfolio";

describe("portfolio and Kanban domain (TypeScript)", () => {
  it("formats phases, project kinds, and priorities", () => {
    expect(phaseLabel("prioritized")).toBe("Prioritized");
    expect(phaseLabel("active")).toBe("Active");
    expect(phaseLabel("pilot")).toBe("Pilot");
    expect(phaseLabel("clock")).toBe("Clock");
    expect(phaseLabel("queue")).toBe("Queue");

    expect(projectKindLabel("git_repository")).toBe("Git Repository");
    expect(projectKindLabel("non_code_workspace")).toBe("Non-Code Workspace");

    expect(priorityLabel("high")).toBe("High");
    expect(priorityLabel("medium")).toBe("Medium");
    expect(priorityLabel("low")).toBe("Low");
  });

  it("groups tasks by column and computes cockpit metrics", () => {
    const projects: Project[] = [
      {
        id: "p1",
        name: "Alpha",
        relative_path: "~/Projects/alpha",
        kind: "git_repository",
        phase: "prioritized",
      },
      {
        id: "p2",
        name: "Studies",
        relative_path: "~/Documents/studies",
        kind: "non_code_workspace",
        phase: "queue",
      },
    ];

    const tasks: Task[] = [
      {
        id: "t1",
        project_id: "p1",
        external_code: "a1",
        title: "Todo",
        description: "",
        status: "todo",
        priority: "high",
        complexity: "light",
        verification_command: null,
        depends_on: [],
        blocked_by: null,
      },
      {
        id: "t2",
        project_id: "p1",
        external_code: null,
        title: "Active",
        description: "",
        status: "in_progress",
        priority: "medium",
        complexity: "standard",
        verification_command: null,
        depends_on: [],
        blocked_by: null,
      },
      {
        id: "t3",
        project_id: "p2",
        external_code: null,
        title: "Decision",
        description: "",
        status: "awaiting_decision",
        priority: "high",
        complexity: "deep",
        verification_command: null,
        depends_on: [],
        blocked_by: "Pick option",
      },
      {
        id: "t4",
        project_id: "p1",
        external_code: null,
        title: "Finished",
        description: "",
        status: "done",
        priority: "low",
        complexity: "light",
        verification_command: null,
        depends_on: [],
        blocked_by: null,
      },
    ];

    const grouped = groupTasksByColumn(tasks);
    expect(grouped.todo).toHaveLength(1);
    expect(grouped.in_progress).toHaveLength(1);
    expect(grouped.awaiting_decision).toHaveLength(1);
    expect(grouped.done).toHaveLength(1);
    expect(grouped.backlog).toHaveLength(0);

    expect(computeCockpitSummary(projects, tasks)).toEqual({
      prioritizedProjects: 1,
      totalProjects: 2,
      todo: 1,
      inProgress: 1,
      blocked: 1,
      done: 1,
    });
  });
});
