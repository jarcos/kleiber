import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ProjectWorkspace } from "./ProjectWorkspace";
import type { Project, Task } from "../domain/portfolio";
import type { SessionRecord } from "../domain/session";

const project: Project = {
  id: "p1",
  name: "PaceLoad",
  relative_path: "~/Projects/paceload",
  kind: "git_repository",
  phase: "prioritized",
};

const task: Task = {
  id: "t1",
  project_id: "p1",
  external_code: null,
  title: "Strava OAuth proxy",
  description: "Implement serverless proxy",
  status: "awaiting_decision",
  priority: "high",
  complexity: "standard",
  verification_command: "sh .gate",
  depends_on: [],
  blocked_by: "Run npm ci?",
};

const session: SessionRecord = {
  id: "s1",
  project_id: "p1",
  task_id: "t1",
  provider_id: "claude-personal",
  provider_name: "Claude Code (Claude Pro)",
  provider_kind: "claude_cli",
  model: "sonnet",
  effort: "medium",
  mode: "conductor",
  status: "running",
  allowed_mcps: [],
  estimated_mcp_tokens_saved: 50000,
  rtk_enabled: false,
  log_path: "",
  tmux_session: "kleiber-s1",
  command_preview: "claude",
  started_at_unix: 100,
  finished_at_unix: null,
  exit_code: null,
  output_summary: "Active",
  worktree_path: "/tmp/worktrees/p1/t1",
};

function baseProps() {
  return {
    project,
    leadThread: {
      project_id: "p1",
      thread_path: "~/.kleiber/projects/p1/lead-thread.md",
      active_provider_id: "claude-personal",
      summary: "Building Strava integration.",
      messages: [
        {
          id: "u1",
          role: "user" as const,
          timestamp_unix: 10,
          provider_name: null,
          model: null,
          text: "Start Strava OAuth proxy",
          spawned_task_ids: [],
          task_id: null,
          session_id: null,
        },
        {
          id: "l1",
          role: "lead" as const,
          timestamp_unix: 11,
          provider_name: "Claude Code (Claude Pro)",
          model: "sonnet",
          text: "Spawned an isolated subagent terminal.",
          spawned_task_ids: ["t1"],
          task_id: null,
          session_id: null,
        },
        {
          id: "s1-ev",
          role: "subagent_event" as const,
          timestamp_unix: 12,
          provider_name: "Claude Code",
          model: "sonnet",
          text: "Waiting on lint fix.",
          spawned_task_ids: [],
          task_id: "t1",
          session_id: "s1",
        },
        {
          id: "sys-1",
          role: "system" as const,
          timestamp_unix: 13,
          provider_name: "Antigravity",
          model: "gemini-4-carbon",
          text: "Lead switched from Claude to Antigravity.",
          spawned_task_ids: [],
          task_id: null,
          session_id: null,
        },
      ],
      raw_markdown: "# Project Lead Thread\n",
    },
    memory: {
      project_id: "p1",
      file_path: "~/Projects/paceload/MEMORY.md",
      content: "# MEMORY\n44 tests pass",
      total_lines: 2,
      exceeds_l0_limit: false,
      exists: true,
    },
    tasks: [task],
    nowRows: [
      {
        task,
        projectName: "PaceLoad",
        tone: "blocked" as const,
        statusLabel: "Needs input · God Mode",
        modelTag: "CLAUDE-CODE / STD",
        latestSession: session,
      },
    ],
    doneRows: [],
    activeRow: {
      task,
      projectName: "PaceLoad",
      tone: "blocked" as const,
      statusLabel: "Needs input · God Mode",
      modelTag: "CLAUDE-CODE / STD",
      latestSession: session,
    },
    sessions: [session],
    openInputRequests: [
      {
        id: "req-1",
        task_id: "t1",
        project_id: "p1",
        kind: "decision_required" as const,
        reason: "Needs approval",
        question: "Run npm ci?",
        answer: null,
        created_at_unix: 10,
        answered_at_unix: null,
      },
    ],
    providers: [
      {
        id: "claude-personal",
        display_name: "Claude Code (Claude Pro)",
        kind: "claude_cli" as const,
        enabled: true,
        available_quota_pct: 90,
        models: { light: "haiku", standard: "sonnet", deep: "opus" },
      },
    ],
    godMode: { label: "God Mode off", tone: "off" as const, detail: "" },
    inspectorTab: "tasks" as "tasks" | "terminal" | "memory",
    inspectorOpen: true,
    sendingLead: false,
    failingOverLead: false,
    launchPlan: null,
    preferredTerminal: "auto" as const,
    effectiveTheme: "dark" as const,
    rhythm: "conductor" as const,
    providerOverride: "",
    capabilitiesText: "",
    launching: false,
    busyKey: null,
    busyLabel: null,
    sessionLogs: [],
    liveSessionTabs: [],
    sharedWorkspaceNotice: null,
    waitingForInputReason: null,
    lastVerification: null,
    onChangeInspectorTab: vi.fn(),
    onToggleInspectorOpen: vi.fn(),
    onSelectTask: vi.fn(),
    onSendLeadMessage: vi.fn().mockResolvedValue(true),
    onFailoverLead: vi.fn().mockResolvedValue(undefined),
    onSaveLeadThread: vi.fn().mockResolvedValue(undefined),
    onPickLeadImages: vi.fn().mockResolvedValue(["/tmp/shot.png"]),
    onReportSubagentToLead: vi.fn().mockResolvedValue(undefined),
    onAnswerInputRequest: vi.fn().mockResolvedValue(undefined),
    onOpenNewTask: vi.fn(),
    onOpenAutopilot: vi.fn(),
    onBootstrapMemory: vi.fn().mockResolvedValue(undefined),
    onSaveMemory: vi.fn().mockResolvedValue(undefined),
    onChangePhase: vi.fn().mockResolvedValue(undefined),
    onOpenWorkspaceDrawer: vi.fn(),
    onChangeRhythm: vi.fn(),
    onReorderTask: vi.fn(),
    onSelectLiveTab: vi.fn(),
    onChangeProviderOverride: vi.fn(),
    onChangeCapabilities: vi.fn(),
    onLaunchSession: vi.fn().mockResolvedValue(undefined),
    onResumeSession: vi.fn().mockResolvedValue(undefined),
    onUnblockTask: vi.fn().mockResolvedValue(undefined),
    onBlockTask: vi.fn().mockResolvedValue(undefined),
    onMarkDone: vi.fn().mockResolvedValue(undefined),
    onVerifyGate: vi.fn().mockResolvedValue(undefined),
    onFailoverSession: vi.fn().mockResolvedValue(undefined),
    onOpenTmuxTerminal: vi.fn().mockResolvedValue(undefined),
    onPtyAttach: vi.fn().mockResolvedValue(undefined),
    onPtyWrite: vi.fn().mockResolvedValue(undefined),
    onPtyResize: vi.fn().mockResolvedValue(undefined),
    onPtyDetach: vi.fn().mockResolvedValue(undefined),
    onOpenUrl: vi.fn().mockResolvedValue(undefined),
    onCopyText: vi.fn().mockResolvedValue(undefined),
    onPtySubscribeData: vi.fn().mockResolvedValue(() => {}),
    onPtySubscribeExit: vi.fn().mockResolvedValue(() => {}),
    onSubscribeFileDrop: vi.fn().mockResolvedValue(() => {}),
    onLoadAttachmentPreview: vi.fn().mockResolvedValue(""),
    onRemoveAttachment: vi.fn().mockResolvedValue(undefined),
    onDeleteTask: vi.fn().mockResolvedValue(undefined),
  };
}

describe("ProjectWorkspace", () => {
  it("renders Lead thread, inline subagent card reply, Lead failover, and sends messages with images", async () => {
    const props = baseProps();
    const user = userEvent.setup();
    render(<ProjectWorkspace {...props} />);

    expect(screen.getByText("Spawned an isolated subagent terminal.")).toBeInTheDocument();
    expect(screen.getByText(/Lead switched from Claude to Antigravity/)).toBeInTheDocument();

    // Reply directly to subagent inline card.
    await user.type(
      screen.getByRole("textbox", { name: "Subagent reply for t1" }),
      "Yes, run npm ci",
    );
    await user.click(screen.getByRole("button", { name: "Reply & Send" }));
    expect(props.onAnswerInputRequest).toHaveBeenCalledWith("req-1", "Yes, run npm ci");

    // Failover Lead button.
    await user.click(screen.getByRole("button", { name: /Failover Lead/ }));
    expect(props.onFailoverLead).toHaveBeenCalledWith(null);

    // Attach image and send a message to the Lead.
    await user.click(screen.getByRole("button", { name: "+ Image" }));
    expect(await screen.findByText("shot.png")).toBeInTheDocument();
    await user.type(
      screen.getByRole("textbox", { name: "Message Project Lead" }),
      "Check Wear OS plan",
    );
    await user.click(screen.getByRole("button", { name: "Send ↵" }));
    expect(props.onSendLeadMessage).toHaveBeenCalledWith(
      "Check Wear OS plan",
      null,
      ["/tmp/shot.png"],
    );
  });

  it("renders Project Home when thread is empty and allows editing Markdown Memory tab", async () => {
    const props = baseProps();
    props.leadThread = { ...props.leadThread!, messages: [] };
    props.inspectorTab = "memory";
    const user = userEvent.setup();
    render(<ProjectWorkspace {...props} />);

    expect(screen.getByText("Unblock waiting task")).toBeInTheDocument();
    expect(screen.getByText("Inspect live subagent")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(props.onSaveMemory).toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Save thread" }));
    expect(props.onSaveLeadThread).toHaveBeenCalled();
  });

  it("lets the operator report a subagent update back to the Project Lead thread", async () => {
    const props = baseProps();
    props.inspectorTab = "terminal";
    const user = userEvent.setup();
    render(<ProjectWorkspace {...props} />);

    await user.type(
      screen.getByRole("textbox", { name: "Report subagent note to Project Lead" }),
      "Proxy tests are green",
    );
    await user.click(screen.getByRole("button", { name: "Sync to Lead" }));
    expect(props.onReportSubagentToLead).toHaveBeenCalledWith(
      "t1",
      "s1",
      "Proxy tests are green",
    );

    await user.click(screen.getByRole("button", { name: "Expand" }));
    expect(screen.getByRole("button", { name: "Narrow" })).toBeInTheDocument();
  });

  it("covers Project Home quick prompts, header actions, image removal, provider selection, and Memory controls", async () => {
    const props = baseProps();
    props.leadThread = { ...props.leadThread!, messages: [] };
    props.inspectorTab = "memory";
    const user = userEvent.setup();
    render(<ProjectWorkspace {...props} />);

    // Header buttons: MEMORY.md, Autopilot, Inspector toggle.
    await user.click(screen.getByRole("button", { name: /MEMORY\.md/ }));
    expect(props.onChangeInspectorTab).toHaveBeenCalledWith("memory");
    await user.click(screen.getByRole("button", { name: /Autopilot/ }));
    expect(props.onOpenAutopilot).toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Hide inspector" }));
    expect(props.onToggleInspectorOpen).toHaveBeenCalled();

    // Quick action cards jump directly to waiting task, live subagent, and Tasks inspector.
    await user.click(screen.getByText("Unblock waiting task"));
    expect(props.onSelectTask).toHaveBeenCalledWith("t1", true);
    await user.click(screen.getByText("Inspect live subagent"));
    expect(props.onSelectTask).toHaveBeenCalledWith("t1", true);
    await user.click(screen.getByText(/Browse \d+ tasks/));
    expect(props.onChangeInspectorTab).toHaveBeenCalledWith("tasks");

    // Attach image then remove it, select provider, and submit via Enter key.
    await user.click(screen.getByRole("button", { name: "+ Image" }));
    expect(await screen.findByText("shot.png")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Remove shot.png" }));
    expect(screen.queryByText("shot.png")).not.toBeInTheDocument();

    await user.selectOptions(
      screen.getByRole("combobox", { name: "Lead provider" }),
      "claude-personal",
    );
    const input = screen.getByRole("textbox", { name: "Message Project Lead" });
    await user.type(input, "Launch tests{Enter}");
    expect(props.onSendLeadMessage).toHaveBeenLastCalledWith(
      "Launch tests",
      "claude-personal",
      [],
    );

    // Memory tab controls: Auto-fill, edit textareas, Unpin, Import / Skills.
    await user.click(screen.getByRole("button", { name: "Auto-fill" }));
    expect(props.onBootstrapMemory).toHaveBeenCalledWith("p1");
    await user.type(screen.getByLabelText("MEMORY.md editor"), "\n- Note");
    await user.type(screen.getByLabelText("lead-thread.md editor"), "\nNote");
    await user.click(screen.getByRole("button", { name: "Unpin" }));
    expect(props.onChangePhase).toHaveBeenCalledWith("p1", "active");
    await user.click(screen.getByRole("button", { name: "Import / Skills" }));
    expect(props.onOpenWorkspaceDrawer).toHaveBeenCalled();
  });

  it("opens terminal and marks done from inline subagent card and task list", async () => {
    const props = baseProps();
    const user = userEvent.setup();
    render(<ProjectWorkspace {...props} />);

    await user.click(screen.getAllByRole("button", { name: "Terminal ↗" })[0]!);
    expect(props.onSelectTask).toHaveBeenCalledWith("t1", true);

    await user.click(screen.getByRole("button", { name: "Mark Done" }));
    expect(props.onMarkDone).toHaveBeenCalledWith("t1");

    await user.click(screen.getByRole("button", { name: /Done \(0\)/ }));
    expect(
      screen.getByText(/No tasks here yet\. Ask the Project Lead/),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Active \(1\)/ }));
  });
});
