import { describe, expect, it } from "vitest";
import { buildProjectActivitySummary, buildUnifiedInbox } from "./lead";
import type { InputRequest } from "./godMode";
import type { Task } from "./portfolio";
import type { SessionRecord } from "./session";

const makeTask = (id: string, over: Partial<Task> = {}): Task => ({
  id,
  project_id: "p1",
  external_code: null,
  title: `Task ${id}`,
  description: "",
  status: "todo",
  priority: "medium",
  complexity: "standard",
  verification_command: null,
  depends_on: [],
  blocked_by: null,
  ...over,
});

const makeSession = (taskId: string, over: Partial<SessionRecord> = {}): SessionRecord => ({
  id: `s-${taskId}`,
  project_id: "p1",
  task_id: taskId,
  provider_id: "claude",
  provider_name: "Claude Code",
  provider_kind: "claude_cli",
  model: "sonnet",
  effort: "medium",
  mode: "conductor",
  status: "running",
  allowed_mcps: [],
  estimated_mcp_tokens_saved: 50000,
  rtk_enabled: false,
  log_path: "",
  tmux_session: `kleiber-${taskId}`,
  command_preview: "claude",
  started_at_unix: 10,
  finished_at_unix: null,
  exit_code: null,
  output_summary: "",
  ...over,
});

describe("Project Lead & Unified Inbox domain helpers", () => {
  it("computes project activity counts cleanly", () => {
    const tasks = [
      makeTask("t-run", { status: "in_progress" }),
      makeTask("t-ask", { status: "awaiting_decision", blocked_by: "Pick DB" }),
      makeTask("t-next", { status: "todo" }),
      makeTask("t-done", { status: "done" }),
    ];
    const summary = buildProjectActivitySummary(
      "p1",
      tasks,
      [makeSession("t-run")],
      [],
    );
    expect(summary).toEqual({
      runningCount: 1,
      needsYouCount: 1,
      upNextCount: 1,
      doneCount: 1,
    });
  });

  it("merges manual blocked tasks and God Mode input requests into one de-duplicated Inbox", () => {
    const tasks = [
      makeTask("t1", { status: "awaiting_decision", blocked_by: "Manual question" }),
      makeTask("t2", { status: "awaiting_decision", blocked_by: "Verification gate failed" }),
      makeTask("t3", { status: "in_progress" }),
      makeTask("t4", { status: "done" }),
    ];
    const requests: InputRequest[] = [
      {
        id: "req-2",
        task_id: "t2",
        project_id: "p1",
        kind: "retry_cap_reached",
        reason: "Gate red",
        question: "Lint failed",
        answer: null,
        created_at_unix: 1,
        answered_at_unix: null,
      },
      {
        id: "req-3",
        task_id: "t3",
        project_id: "p1",
        kind: "providers_exhausted",
        reason: "No quota",
        question: "All providers exhausted",
        answer: null,
        created_at_unix: 2,
        answered_at_unix: null,
      },
    ];

    const inbox = buildUnifiedInbox(
      tasks,
      [{ id: "p1", name: "PaceLoad" }],
      [makeSession("t2")],
      requests,
    );
    expect(inbox).toHaveLength(3);
    expect(inbox[0]).toMatchObject({
      task: tasks[0],
      projectName: "PaceLoad",
      category: "decision",
      hasLiveTerminal: false,
    });
    expect(inbox[1]).toMatchObject({
      task: tasks[1],
      category: "gate",
      hasLiveTerminal: true,
      summary: "Lint failed",
    });
    expect(inbox[2]).toMatchObject({
      task: tasks[2],
      category: "quota",
    });
  });
});
