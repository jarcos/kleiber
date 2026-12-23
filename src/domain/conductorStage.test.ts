import { describe, expect, it } from "vitest";
import {
  buildProjectLiveSessionTabs,
  buildSharedWorkspaceNotice,
  buildTaskRowPresentation,
  classifyInputRequest,
  classifyTaskBlocker,
  describeSessionWorktree,
  filterTasksForScope,
  isWideScope,
  partitionProjects,
  splitNowAndDone,
} from "./conductorStage";
import type { Project, Task, TaskCompletion } from "./portfolio";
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
    expect(filterTasksForScope(tasks, { kind: "god_mode" })).toHaveLength(0);
    expect(isWideScope({ kind: "god_mode" })).toBe(true);
    expect(isWideScope({ kind: "insights" })).toBe(true);
    expect(isWideScope({ kind: "project", projectId: "kona" })).toBe(true);
    expect(isWideScope({ kind: "decisions" })).toBe(true);
    expect(isWideScope({ kind: "ready" })).toBe(false);

    const { now, done } = splitNowAndDone(tasks);
    expect(done).toHaveLength(1);
    expect(now[0]!.status).toBe("awaiting_decision");
    expect(now[1]!.status).toBe("in_progress");
    expect(now[2]!.status).toBe("verification");
  });

  it("builds task row presentation labels and model tags", () => {
    const blocked = buildTaskRowPresentation(tasks[0]!, projects, sessions);
    expect(blocked.tone).toBe("blocked");
    expect(blocked.modelTag).toBe("AUTO / DEEP");

    const running = buildTaskRowPresentation(tasks[1]!, projects, sessions);
    expect(running.statusLabel).toBe("In Progress · tmux");
    expect(running.modelTag).toBe("ANTIGRAVITY / STD");

    const ready = buildTaskRowPresentation(tasks[2]!, projects, sessions);
    expect(ready.statusLabel).toBe("Ready");
    expect(ready.modelTag).toBe("AUTO / LIGHT");

    const verified = buildTaskRowPresentation(tasks[3]!, projects, sessions);
    expect(verified.statusLabel).toBe("Done");
    expect(verified.tone).toBe("ready");
    const rowFor = (completion: TaskCompletion) =>
      buildTaskRowPresentation({ ...tasks[3]!, completion }, projects, sessions);
    expect(rowFor("gate_passed")).toMatchObject({
      tone: "verified",
      statusLabel: "Verified · .gate",
    });
    expect(rowFor("no_gate")).toMatchObject({
      tone: "ready",
      statusLabel: "Done · No gate",
    });
    expect(rowFor("manual").statusLabel).toBe("Done · Manual");

    const backlog = buildTaskRowPresentation(tasks[4]!, projects, sessions);
    expect(backlog.statusLabel).toBe("Backlog");

    const verify = buildTaskRowPresentation(tasks[5]!, projects, sessions);
    expect(verify.statusLabel).toBe("Gate · Verification");
  });

  it("builds project live session tabs sorted stably with needs-input and exited indicators", () => {
    const multiSessions: SessionRecord[] = [
      {
        ...sessions[0]!,
        id: "s-later",
        project_id: "kona",
        task_id: "t1",
        provider_id: "claude-personal",
        provider_name: "Claude Code (Claude Pro)",
        provider_kind: "claude_cli",
        model: "opus",
        tmux_session: "kleiber-s-later",
        started_at_unix: 200,
      },
      {
        ...sessions[0]!,
        id: "s-earlier",
        project_id: "kona",
        task_id: "t2",
        provider_name: "Antigravity (Google AI Pro)",
        model: "gemini-4-carbon-medium",
        tmux_session: "kleiber-s-earlier",
        started_at_unix: 100,
      },
      {
        ...sessions[0]!,
        id: "s-exited",
        project_id: "kona",
        task_id: "t3",
        status: "completed",
        tmux_session: "kleiber-s-exited",
        started_at_unix: 150,
      },
      {
        ...sessions[0]!,
        id: "s-other-project",
        project_id: "uoc",
        task_id: "t5",
        tmux_session: "kleiber-s-other",
        started_at_unix: 50,
      },
    ];

    const tabs = buildProjectLiveSessionTabs(
      "kona",
      tasks,
      multiSessions,
      { "kleiber-s-later": "Permission approval required" },
      { "kleiber-s-exited": true },
    );

    expect(tabs).toHaveLength(3);
    expect(tabs.map((t) => t.sessionId)).toEqual([
      "s-earlier",
      "s-exited",
      "s-later",
    ]);
    expect(tabs[0]).toMatchObject({
      taskId: "t2",
      taskTitle: "Sync HealthKit",
      providerLabel: "Antigravity",
      model: "gemini-4-carbon-medium",
      state: "live",
      waitingReason: null,
    });
    expect(tabs[1]).toMatchObject({
      taskId: "t3",
      taskTitle: "Copy tweak",
      state: "exited",
      waitingReason: null,
    });
    expect(tabs[2]).toMatchObject({
      taskId: "t1",
      taskTitle: "Fix memory leak",
      providerLabel: "Claude Code",
      model: "opus",
      state: "needs_input",
      waitingReason: "Permission approval required",
    });

    // Returns empty list when projectId is null.
    expect(buildProjectLiveSessionTabs(null, tasks, multiSessions, {}, {})).toEqual([]);
  });

  it("drops stale exited tab when the same task launches a fresh running session", () => {
    const replacedSessions: SessionRecord[] = [
      {
        ...sessions[0]!,
        id: "s-old",
        task_id: "t2",
        status: "completed",
        tmux_session: "kleiber-s-old",
        started_at_unix: 100,
      },
      {
        ...sessions[0]!,
        id: "s-new",
        task_id: "t2",
        status: "running",
        tmux_session: "kleiber-s-new",
        started_at_unix: 200,
      },
    ];

    const tabs = buildProjectLiveSessionTabs(
      "kona",
      tasks,
      replacedSessions,
      {},
      { "kleiber-s-old": true },
    );
    expect(tabs).toHaveLength(1);
    expect(tabs[0]!.sessionId).toBe("s-new");
    expect(tabs[0]!.state).toBe("live");
  });

  it("tells the user a concurrent session in a git repository gets its own worktree", () => {
    // No notice when the only running session is the selected task itself.
    expect(buildSharedWorkspaceNotice(projects[0]!, "t2", sessions)).toBeNull();
    // No notice when project or taskId is missing.
    expect(buildSharedWorkspaceNotice(null, "t1", sessions)).toBeNull();

    const notice = buildSharedWorkspaceNotice(projects[0]!, "t3", sessions);
    expect(notice).not.toBeNull();
    expect(notice!.activeCount).toBe(1);
    expect(notice!.isolatedWorktree).toBe(true);
    expect(notice!.hasOrchestratorRunning).toBe(false);
    expect(notice!.message).toContain("Kona Coach");
    expect(notice!.message).toContain("kleiber/t3");

    // Even next to an Orchestrator session, git repositories isolate instead of blocking.
    const orchSessions: SessionRecord[] = [
      { ...sessions[0]!, id: "s-orch", mode: "orchestrator", tmux_session: null },
    ];
    const isolated = buildSharedWorkspaceNotice(projects[0]!, "t3", orchSessions);
    expect(isolated!.isolatedWorktree).toBe(true);
    expect(isolated!.hasOrchestratorRunning).toBe(false);
  });

  it("keeps the shared-tree warnings for non-code workspaces", () => {
    const uocSessions: SessionRecord[] = [
      { ...sessions[0]!, id: "s-uoc", project_id: "uoc", task_id: "u1" },
    ];
    const notice = buildSharedWorkspaceNotice(projects[1]!, "u2", uocSessions);
    expect(notice!.isolatedWorktree).toBe(false);
    expect(notice!.hasOrchestratorRunning).toBe(false);
    expect(notice!.message).toContain("overwrite");

    const orchNotice = buildSharedWorkspaceNotice(projects[1]!, "u2", [
      { ...uocSessions[0]!, mode: "orchestrator", tmux_session: null },
    ]);
    expect(orchNotice!.hasOrchestratorRunning).toBe(true);
    expect(orchNotice!.message).toContain("Orchestrator");
  });

  it("classifies blocker tones and extracts isolated worktree summaries", () => {
    expect(describeSessionWorktree(null)).toBeNull();
    expect(describeSessionWorktree(sessions[0]!)).toBeNull();
    expect(
      describeSessionWorktree({
        ...sessions[0]!,
        worktree_path: "/tmp/worktrees/kleiber/kleiber-audit-2",
      }),
    ).toEqual({
      branch: "kleiber/kleiber-audit-2",
      path: "/tmp/worktrees/kleiber/kleiber-audit-2",
    });

    const gateTask: Task = {
      ...tasks[0]!,
      id: "tg",
      blocked_by: "Verification gate failed: tests red",
    };
    const gateRow = buildTaskRowPresentation(gateTask, projects, sessions);
    expect(gateRow.tone).toBe("error");
    expect(gateRow.statusLabel).toBe("Blocked · .gate red");

    const quotaTask: Task = {
      ...tasks[0]!,
      id: "tq",
      blocked_by: "All providers exhausted (out of quota)",
    };
    const quotaRow = buildTaskRowPresentation(quotaTask, projects, sessions);
    expect(quotaRow.tone).toBe("quota");
    expect(quotaRow.statusLabel).toBe("Paused · Quota");

    const godDecisionRow = buildTaskRowPresentation(tasks[0]!, projects, sessions, [
      {
        id: "in-1",
        task_id: "t1",
        project_id: "kona",
        kind: "decision_required",
        reason: "r",
        question: "Which DB?",
        answer: null,
        created_at_unix: 1,
        answered_at_unix: null,
      },
    ]);
    expect(godDecisionRow.tone).toBe("blocked");
    expect(godDecisionRow.statusLabel).toBe("Needs input · God Mode");
    expect(classifyTaskBlocker(tasks[1]!)).toBeNull();

    const codexRow = buildTaskRowPresentation(tasks[1]!, projects, [
      { ...sessions[0]!, provider_kind: "codex_cli" },
    ]);
    expect(codexRow.modelTag).toBe("CODEX / STD");
  });

  it("tells failed launches and missing quota apart from failed gates", () => {
    const retryCap = (question: string) =>
      classifyInputRequest({
        id: "r1",
        task_id: "t1",
        project_id: "kona",
        kind: "retry_cap_reached",
        reason: "God Mode reached 2 failed attempt(s).",
        question,
        answer: null,
        created_at_unix: 1,
        answered_at_unix: null,
      });
    expect(retryCap("Verification gate failed:\n1 test failed")).toBe(
      "gate_failed",
    );
    expect(
      retryCap("Session failed: no enabled provider has remaining quota available"),
    ).toBe("quota");
    expect(retryCap("Session failed: project folder does not exist")).toBe(
      "decision",
    );
  });
});
