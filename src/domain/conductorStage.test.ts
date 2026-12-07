import { describe, expect, it } from "vitest";
import {
  buildTaskRowPresentation,
  filterTasksForScope,
  partitionProjects,
  splitNowAndDone,
} from "./conductorStage";
import type { Project, Task } from "./portfolio";
import type { SessionRecord } from "./session";

describe("conductorStage pure domain helpers", () => {
  const projects: Project[] = [
    {
      id: "kona",
      name: "Kona Coach",
      relative_path: "~/Projects/kona",
      kind: "git_repository",
      phase: "prioritized",
    },
    {
      id: "uoc",
      name: "UOC",
      relative_path: "~/Docs/uoc",
      kind: "non_code_workspace",
      phase: "queue",
    },
  ];

  const tasks: Task[] = [
    {
      id: "t1",
      project_id: "kona",
      external_code: "k1",
      title: "Fix memory leak",
      description: "",
      status: "awaiting_decision",
      priority: "high",
      complexity: "deep",
      verification_command: "sh .gate",
      depends_on: [],
      blocked_by: "Choose strategy",
    },
    {
      id: "t2",
      project_id: "kona",
      external_code: "k2",
      title: "Sync HealthKit",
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
      project_id: "kona",
      external_code: "k3",
      title: "Copy tweak",
      description: "",
      status: "todo",
      priority: "low",
      complexity: "light",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    },
    {
      id: "t4",
      project_id: "kona",
      external_code: "k4",
      title: "Closed task",
      description: "",
      status: "done",
      priority: "medium",
      complexity: "standard",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    },
    {
      id: "t5",
      project_id: "uoc",
      external_code: "u1",
      title: "Future backlog",
      description: "",
      status: "backlog",
      priority: "low",
      complexity: "light",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    },
    {
      id: "t6",
      project_id: "kona",
      external_code: "k6",
      title: "Check coverage",
      description: "",
      status: "verification",
      priority: "high",
      complexity: "standard",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    },
  ];

  const sessions: SessionRecord[] = [
    {
      id: "s1",
      project_id: "kona",
      task_id: "t2",
      provider_id: "antigravity",
      provider_name: "Antigravity",
      provider_kind: "agy_cli",
      model: "gemini-4-carbon-medium",
      effort: "medium",
      mode: "conductor",
      status: "running",
      allowed_mcps: [],
      estimated_mcp_tokens_saved: 38000,
      rtk_enabled: true,
      log_path: "s1.jsonl",
      tmux_session: "kleiber-s1",
      command_preview: "agy",
      started_at_unix: 100,
      finished_at_unix: null,
      exit_code: null,
      output_summary: "Active",
    },
  ];

  it("partitions focused vs parked projects with status dots and counts", () => {
    const { focused, parked } = partitionProjects(projects, tasks, sessions);
    expect(focused).toHaveLength(1);
    expect(focused[0]!.dotTone).toBe("amber");
    expect(focused[0]!.openCount).toBe(4);
    expect(parked).toHaveLength(1);
    expect(parked[0]!.dotTone).toBe("green");
  });

  it("filters tasks by sidebar scope and sorts Now before Done", () => {
    expect(filterTasksForScope(tasks, { kind: "project", projectId: "kona" })).toHaveLength(5);
    expect(filterTasksForScope(tasks, { kind: "decisions" })).toHaveLength(1);
    expect(filterTasksForScope(tasks, { kind: "ready" })).toHaveLength(2);
    expect(filterTasksForScope(tasks, { kind: "insights" })).toHaveLength(0);

    const { now, done } = splitNowAndDone(tasks);
    expect(done).toHaveLength(1);
    expect(now[0]!.status).toBe("awaiting_decision");
    expect(now[1]!.status).toBe("in_progress");
    expect(now[2]!.status).toBe("verification");
  });

  it("builds task row presentation labels and model tags", () => {
    const blocked = buildTaskRowPresentation(tasks[0]!, projects, sessions);
    expect(blocked.tone).toBe("blocked");
    expect(blocked.modelTag).toBe("CLAUDE-CODE / DEEP");

    const running = buildTaskRowPresentation(tasks[1]!, projects, sessions);
    expect(running.statusLabel).toBe("In Progress · tmux");
    expect(running.modelTag).toBe("ANTIGRAVITY / STD");

    const ready = buildTaskRowPresentation(tasks[2]!, projects, sessions);
    expect(ready.statusLabel).toBe("Ready · 0 MCP");
    expect(ready.modelTag).toBe("ANTIGRAVITY / LIGHT");

    const verified = buildTaskRowPresentation(tasks[3]!, projects, sessions);
    expect(verified.tone).toBe("verified");

    const backlog = buildTaskRowPresentation(tasks[4]!, projects, sessions);
    expect(backlog.statusLabel).toBe("Backlog");

    const verify = buildTaskRowPresentation(tasks[5]!, projects, sessions);
    expect(verify.statusLabel).toBe("Gate · Verification");
  });
});
