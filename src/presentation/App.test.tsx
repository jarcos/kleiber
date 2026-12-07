import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { SystemPort } from "../application/systemPort";
import type { Project, Task } from "../domain/portfolio";
import type { SessionRecord } from "../domain/session";
import { App } from "./App";

function createInMemorySystem(): SystemPort {
  const projects: Project[] = [
    {
      id: "p1",
      name: "Alpha Project",
      relative_path: "~/Projects/alpha",
      kind: "git_repository",
      phase: "prioritized",
    },
  ];
  const tasks: Task[] = [
    {
      id: "t1",
      project_id: "p1",
      external_code: "a1",
      title: "Define contract",
      description: "",
      status: "awaiting_decision",
      priority: "high",
      complexity: "standard",
      verification_command: null,
      depends_on: [],
      blocked_by: "Confirm schema",
    },
  ];
  const sessions: SessionRecord[] = [];
  const memories = new Map<string, string>([
    ["p1", "# MEMORY.md — Alpha Project\n- Ready"],
  ]);

  return {
    getHealth: vi.fn().mockResolvedValue({
      app_name: "Kleiber",
      version: "0.1.0",
      configured_providers: [
        {
          id: "antigravity",
          display_name: "Antigravity (Google AI Pro)",
          kind: "agy_cli",
          enabled: true,
          available_quota_pct: 70,
          models: {
            light: "gemini-4-hydrogen-low",
            standard: "gemini-4-carbon-medium",
            deep: "gemini-4-neon-high",
          },
        },
        {
          id: "claude-personal",
          display_name: "Claude Code (Claude Pro)",
          kind: "claude_cli",
          enabled: true,
          available_quota_pct: 70,
          models: {
            light: "sonnet",
            standard: "sonnet",
            deep: "opus",
          },
        },
      ],
      open_source_mode: true,
    }),
    recommendRouting: vi.fn().mockImplementation(async (complexity) => ({
      provider_id: complexity === "deep" ? "claude-personal" : "antigravity",
      provider_name:
        complexity === "deep"
          ? "Claude Code (Claude Pro)"
          : "Antigravity (Google AI Pro)",
      provider_kind: complexity === "deep" ? "claude_cli" : "agy_cli",
      model:
        complexity === "deep"
          ? "opus"
          : complexity === "light"
            ? "gemini-4-hydrogen-low"
            : "gemini-4-carbon-medium",
      effort:
        complexity === "deep"
          ? "high"
          : complexity === "light"
            ? "low"
            : "medium",
      reason: `Recommendation for ${complexity}`,
    })),
    listProjects: vi.fn().mockImplementation(async () => [...projects]),
    registerProject: vi.fn().mockImplementation(async (cmd) => {
      projects.push(cmd);
      return cmd;
    }),
    changeProjectPhase: vi.fn().mockImplementation(async (id, phase) => {
      const p = projects.find((item) => item.id === id)!;
      p.phase = phase;
      return { ...p };
    }),
    listTasks: vi.fn().mockImplementation(async (filter) =>
      tasks.filter((t) => {
        if (filter.project_id && t.project_id !== filter.project_id) {
          return false;
        }
        return true;
      }),
    ),
    createTask: vi.fn().mockImplementation(async (input) => {
      tasks.push(input);
      return input;
    }),
    moveTask: vi.fn().mockImplementation(async (id, status) => {
      const t = tasks.find((item) => item.id === id)!;
      t.status = status;
      return { ...t };
    }),
    blockTask: vi.fn().mockImplementation(async (id, reason) => {
      const t = tasks.find((item) => item.id === id)!;
      t.blocked_by = reason;
      t.status = "awaiting_decision";
      return { ...t };
    }),
    unblockTask: vi.fn().mockImplementation(async (id) => {
      const t = tasks.find((item) => item.id === id)!;
      t.blocked_by = null;
      t.status = "todo";
      return { ...t };
    }),
    importTasks: vi.fn().mockResolvedValue({
      imported: 2,
      skipped_duplicates: 1,
    }),
    readMemory: vi.fn().mockImplementation(async (id) => {
      const content = memories.get(id) ?? "# MEMORY.md";
      return {
        project_id: id,
        content,
        total_lines: content.split("\n").length,
        exceeds_l0_limit: false,
      };
    }),
    saveMemory: vi.fn().mockImplementation(async (id, content) => {
      memories.set(id, content);
      return {
        project_id: id,
        content,
        total_lines: content.split("\n").length,
        exceeds_l0_limit: false,
      };
    }),
    exportKanban: vi.fn().mockResolvedValue("~/Projects/alpha/kanban.md"),
    prepareTaskLaunch: vi.fn().mockImplementation(async (input) => ({
      project_id: "p1",
      project_name: "Alpha Project",
      working_dir: "~/Projects/alpha",
      task_id: input.task_id,
      task_title: "Define contract",
      mode: input.mode,
      recommendation: {
        provider_id: input.provider_override ?? "claude-personal",
        provider_name: "Claude Code (Claude Pro)",
        provider_kind: "claude_cli",
        model: "sonnet",
        effort: "medium",
        reason: "Balanced task",
      },
      mcp_selection: {
        selected_servers: input.required_capabilities.length ? ["design-canvas"] : [],
        omitted_servers: ["browser-automation", "messaging"],
        estimated_tokens_saved: 38000,
      },
      context_pack: {
        prompt_markdown: "# Fresh-Context Task Brief — Alpha Project",
        estimated_tokens: 180,
        l0_memory_lines: 2,
        warnings: [],
      },
      rtk_enabled: true,
      command_preview: "claude --model sonnet --strict-mcp-config ...",
    })),
    launchTaskSession: vi.fn().mockImplementation(async (input) => {
      const record: SessionRecord = {
        id: "sess-t1-1",
        project_id: "p1",
        task_id: input.task_id,
        provider_id: input.provider_override ?? "claude-personal",
        provider_name: "Claude Code (Claude Pro)",
        provider_kind: "claude_cli",
        model: "sonnet",
        effort: "medium",
        mode: input.mode,
        status: "running",
        allowed_mcps: [],
        estimated_mcp_tokens_saved: 38000,
        rtk_enabled: true,
        log_path: "~/.kleiber/logs/sess-t1-1.jsonl",
        tmux_session: "kleiber-sess-t1-1",
        command_preview: "claude --model sonnet",
        started_at_unix: 1000,
        finished_at_unix: null,
        exit_code: null,
        output_summary: "Conductor session active in tmux",
      };
      sessions.push(record);
      return record;
    }),
    listSessions: vi.fn().mockImplementation(async () => [...sessions]),
    readSessionLogs: vi.fn().mockResolvedValue([
      {
        timestamp_unix: 1000,
        stream: "system",
        message: "Launching Claude Code (sonnet)",
      },
    ]),
    tmuxCapturePane: vi.fn().mockResolvedValue("claude> Ready for input\n"),
    tmuxSendKeys: vi.fn().mockResolvedValue(undefined),
    listQuotas: vi.fn().mockResolvedValue([
      {
        provider_id: "antigravity",
        available_pct: 40,
        sessions_launched: 3,
        rate_limit_hits: 0,
        last_updated_unix: 1000,
      },
      {
        provider_id: "claude-personal",
        available_pct: 12,
        sessions_launched: 5,
        rate_limit_hits: 1,
        last_updated_unix: 1000,
      },
    ]),
    setProviderQuota: vi.fn().mockImplementation(async (providerId, pct) => ({
      provider_id: providerId,
      available_pct: pct,
      sessions_launched: 0,
      rate_limit_hits: 0,
      last_updated_unix: 2000,
    })),
    failoverSession: vi.fn().mockImplementation(async () => {
      const next: SessionRecord = {
        id: "sess-failover-2",
        project_id: "p1",
        task_id: "t1",
        provider_id: "antigravity",
        provider_name: "Antigravity (Google AI Pro)",
        provider_kind: "agy_cli",
        model: "gemini-4-carbon-medium",
        effort: "medium",
        mode: "conductor",
        status: "running",
        allowed_mcps: [],
        estimated_mcp_tokens_saved: 38000,
        rtk_enabled: true,
        log_path: "~/.kleiber/logs/sess-failover-2.jsonl",
        tmux_session: "kleiber-failover-2",
        command_preview: "agy",
        started_at_unix: 2000,
        finished_at_unix: null,
        exit_code: null,
        output_summary: "Resumed on alternate provider",
      };
      sessions.push(next);
      return {
        handoff_path: "~/Projects/alpha/docs/handoffs/t1-failover.md",
        previous_provider: "Claude Code (Claude Pro)",
        new_session: next,
      };
    }),
    verifySessionGate: vi.fn().mockResolvedValue({
      session_id: "sess-t1-1",
      task_id: "t1",
      evaluation: {
        verdict: "passed",
        command: "sh .gate",
        exit_code: 0,
        tail_output: "=== GATE GREEN ===",
      },
      task_closed: true,
      memory_updated: true,
    }),
    runAutonomousBatch: vi.fn().mockResolvedValue({
      attempted: 1,
      closed: 1,
      blocked: 0,
      notified: true,
      outcomes: [
        {
          task_id: "t1",
          task_title: "Define contract",
          session_id: "sess-batch-1",
          verdict: "passed",
          task_closed: true,
          attempts: 1,
          blocked_reason: null,
        },
      ],
    }),
    getTelemetryOverview: vi.fn().mockResolvedValue({
      total_runs: 3,
      pass_rate_pct: 67,
      total_mcp_tokens_saved: 114000,
      by_model: [
        {
          provider_id: "claude-personal",
          provider_name: "Claude Code (Claude Pro)",
          model: "sonnet",
          complexity: "standard",
          total_runs: 3,
          passed_runs: 2,
          pass_rate_pct: 67,
          total_mcp_tokens_saved: 114000,
          avg_duration_secs: 55,
        },
      ],
      proposals: [
        {
          id: "prop-1",
          project_id: "p1",
          kind: "update_memory_rule",
          title: "Record clippy guardrail",
          rationale: "Repeated lint failure",
          suggested_change: "Run cargo clippy before commit",
          status: "pending",
          created_at_unix: 1000,
        },
      ],
    }),
    evaluateProposals: vi.fn().mockResolvedValue([]),
    decideProposal: vi.fn().mockImplementation(async (id, approve) => ({
      id,
      project_id: "p1",
      kind: "update_memory_rule",
      title: "Record clippy guardrail",
      rationale: "Repeated lint failure",
      suggested_change: "Run cargo clippy before commit",
      status: approve ? "approved" : "dismissed",
      created_at_unix: 1000,
    })),
    syncProjectSkills: vi.fn().mockResolvedValue({
      project_id: "p1",
      skills_synced: 4,
      files_written: [
        ".claude/skills/kleiber-start-task/SKILL.md",
        ".agent/skills/kleiber-start-task/SKILL.md",
      ],
    }),
  };
}

describe("Kleiber App", () => {
  it("renders Cockpit, unblocks human decisions, tests router, and opens board", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);

    expect(
      await screen.findByText(/v0\.1\.0 · Open Source MIT/),
    ).toBeInTheDocument();
    expect(await screen.findByText("Confirm schema")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Unblock" }));
    await waitFor(() => {
      expect(
        screen.getByText(/No human decisions are blocking tasks/),
      ).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Deep" }));
    expect(await screen.findByText("opus")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Open board/ }));
    expect(screen.getByLabelText("Filter by project")).toBeInTheDocument();
  });

  it("operates Unified Kanban: filter, create, move, block, unblock, and import", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await screen.findByText("Alpha Project");

    await user.click(screen.getByRole("button", { name: "Unified Kanban" }));

    await user.selectOptions(
      screen.getByLabelText("Filter by project"),
      "p1",
    );
    await user.click(screen.getByLabelText("Prioritized projects only"));

    await user.selectOptions(screen.getByLabelText("New task project"), "p1");
    await user.selectOptions(screen.getByLabelText("Priority"), "high");
    await user.selectOptions(screen.getByLabelText("Complexity"), "deep");
    await user.type(
      screen.getByPlaceholderText("Task title..."),
      "Write tests",
    );
    await user.click(screen.getByRole("button", { name: "Add" }));
    expect(await screen.findByText("Write tests")).toBeInTheDocument();

    await user.selectOptions(
      screen.getByLabelText("Status of Write tests"),
      "in_progress",
    );
    expect(system.moveTask).toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Block" }));
    expect(system.blockTask).toHaveBeenCalled();

    const unblockButtons = await screen.findAllByRole("button", {
      name: "Unblock",
    });
    await user.click(unblockButtons[0]!);
    expect(system.unblockTask).toHaveBeenCalled();

    await user.selectOptions(
      screen.getByLabelText("Import format"),
      "markdown_kanban",
    );
    await user.type(
      screen.getByPlaceholderText("~/Projects/demo/FEATURES.json"),
      "~/Projects/alpha/BOARD.md",
    );
    await user.click(screen.getByRole("button", { name: "Import" }));
    expect(
      await screen.findByText(/2 imported, 1 duplicates skipped/),
    ).toBeInTheDocument();
  });

  it("launches a fresh-context session via Smart Launcher and interacts with Conductor tmux", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await screen.findByText("Alpha Project");

    await user.click(screen.getByRole("button", { name: "Unified Kanban" }));
    await user.click(screen.getByRole("button", { name: "Start" }));

    expect(
      await screen.findByRole("dialog", { name: "Smart Task Launcher" }),
    ).toBeInTheDocument();
    expect(await screen.findByText(/rtk active/)).toBeInTheDocument();

    await user.selectOptions(
      screen.getByLabelText("Execution mode"),
      "orchestrator",
    );
    await user.selectOptions(
      screen.getByLabelText("Provider override"),
      "claude-personal",
    );
    await user.type(
      screen.getByPlaceholderText("e.g. design, browser"),
      "design",
    );

    await user.click(screen.getByRole("button", { name: "Launch Session" }));

    expect(
      await screen.findByText(/Session launched on Claude Code/),
    ).toBeInTheDocument();
    expect(
      await screen.findByText(/Launching Claude Code \(sonnet\)/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Refresh pane" }));
    expect(
      await screen.findByText(/Ready for input/),
    ).toBeInTheDocument();

    await user.type(
      screen.getByPlaceholderText("Send input to tmux session..."),
      "run tests",
    );
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(system.tmuxSendKeys).toHaveBeenCalledWith(
      "kleiber-sess-t1-1",
      "run tests",
    );

    await user.click(
      screen.getByRole("button", { name: "Verify Gate & Close" }),
    );
    expect(
      await screen.findByText(/Gate passed: task closed and MEMORY\.md updated/),
    ).toBeInTheDocument();
    expect(await screen.findByText(/=== GATE GREEN ===/)).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Failover Provider" }),
    );
    expect(
      await screen.findByText(/Failover from Claude Code/),
    ).toBeInTheDocument();
  });

  it("resets live provider quotas and navigates with Cmd+K Command Palette", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await screen.findByText("Alpha Project");

    await user.click(
      screen.getByRole("button", {
        name: "Reset quota for Claude Code (Claude Pro)",
      }),
    );
    expect(
      await screen.findByText(/Quota reset to 100% for claude-personal/),
    ).toBeInTheDocument();

    await user.keyboard("{Meta>}k{/Meta}");
    expect(
      await screen.findByRole("dialog", { name: "Command Palette" }),
    ).toBeInTheDocument();

    const search = screen.getByLabelText("Command Palette search");
    await user.type(search, "~/Projects/alpha");
    await user.click(screen.getByRole("button", { name: /~\/Projects\/alpha/ }));
    expect(await screen.findByLabelText("MEMORY.md editor")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Quick jump/ }));
    await user.type(screen.getByLabelText("Command Palette search"), "Go to Cockpit");
    await user.click(screen.getByRole("button", { name: /Go to Cockpit/ }));
    expect(await screen.findByText(/Connected Providers/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Quick jump/ }));
    await user.keyboard("{Escape}");
    expect(
      screen.queryByRole("dialog", { name: "Command Palette" }),
    ).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Quick jump/ }));
    await user.type(
      screen.getByLabelText("Command Palette search"),
      "Define contract",
    );
    await user.click(screen.getByRole("button", { name: /Define contract/ }));
    expect(
      await screen.findByRole("dialog", { name: "Smart Task Launcher" }),
    ).toBeInTheDocument();
  });

  it("manages Portfolio, edits MEMORY.md, and exports kanban.md", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await screen.findByText("Alpha Project");

    await user.click(
      screen.getByRole("button", { name: "Portfolio & Memory" }),
    );

    await user.type(screen.getByPlaceholderText("Project name"), "Studies");
    await user.type(
      screen.getByPlaceholderText("~/Projects/my-app"),
      "~/Documents/studies",
    );
    await user.selectOptions(
      screen.getByLabelText("Project kind"),
      "non_code_workspace",
    );
    await user.click(screen.getByRole("button", { name: "Add project" }));
    expect(await screen.findByText("Studies")).toBeInTheDocument();

    await user.selectOptions(
      screen.getByLabelText("Phase of Alpha Project"),
      "active",
    );
    expect(system.changeProjectPhase).toHaveBeenCalledWith("p1", "active");

    await user.click(screen.getByText("Alpha Project"));
    const editor = await screen.findByLabelText("MEMORY.md editor");
    await user.type(editor, "\n- New decision");
    await user.click(screen.getByRole("button", { name: "Save MEMORY.md" }));
    expect(await screen.findByText(/MEMORY\.md saved/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Export kanban.md" }));
    expect(await screen.findByText(/Kanban exported/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Sync SKILL.md" }));
    expect(
      await screen.findByText(/Synced 4 portable skills/),
    ).toBeInTheDocument();
  });

  it("runs autonomous orchestrator batch, inspects telemetry, and decides proposals", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await screen.findByText("Alpha Project");

    await user.click(
      screen.getByRole("button", { name: "Orchestrator & Insights" }),
    );
    expect(await screen.findByText("67% green")).toBeInTheDocument();
    expect(await screen.findByText("Record clippy guardrail")).toBeInTheDocument();

    await user.selectOptions(
      screen.getByLabelText("Batch project scope"),
      "p1",
    );
    await user.selectOptions(screen.getByLabelText("Batch max tasks"), "3");
    await user.click(
      screen.getByRole("button", { name: "Run Autonomous Batch" }),
    );
    expect(
      await screen.findByText(/Autonomous batch complete: 1\/1 closed green/),
    ).toBeInTheDocument();
    expect(await screen.findByText(/ntfy sent/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Analyze Now" }));
    expect(
      await screen.findByText(/Telemetry analyzed: 0 new proposal/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Approve" }));
    expect(
      await screen.findByText(/Proposal "Record clippy guardrail" approved/),
    ).toBeInTheDocument();
  });

  it("displays an alert when core communication fails", async () => {
    const system = createInMemorySystem();
    system.getHealth = vi
      .fn()
      .mockRejectedValue(new Error("Connection failed"));

    render(<App system={system} />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Connection failed",
    );
  });
});
