import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { SystemPort } from "../application/systemPort";
import type { GodModeOverview } from "../domain/godMode";
import type { Project, Task } from "../domain/portfolio";
import type { SessionRecord } from "../domain/session";
import type { AppSettings } from "../domain/settings";
import { DEFAULT_APPEARANCE } from "../domain/appearance";
import { DEFAULT_LAYOUT } from "../domain/layout";
import { App } from "./App";

function createGodModeFake(over: Partial<GodModeOverview> = {}) {
  const overview: GodModeOverview = {
    snapshot: {
      status: "off",
      enabled: false,
      max_concurrent: 2,
      in_flight: [],
      idle_reason: null,
    },
    running: [],
    manual_sessions: [],
    manual_active_count: 0,
    queued: [
      {
        task_id: "t1",
        project_id: "p1",
        title: "Fix audio session memory leak",
        priority: "high",
        complexity: "deep",
        age_rank: 0,
      },
    ],
    waiting: [
      {
        id: "input-t9-1",
        task_id: "t9",
        project_id: "p1",
        kind: "decision_required",
        reason: "The agent asked for a decision.",
        question: "Which storage backend?",
        answer: null,
        created_at_unix: 1,
        answered_at_unix: null,
      },
    ],
    excluded_project_ids: [],
    ...over,
  };
  let changed: ((snapshot: GodModeOverview["snapshot"]) => void) | null = null;
  return {
    emitChanged: () => changed?.(overview.snapshot),
    port: {
      getGodModeOverview: vi.fn().mockImplementation(async () => ({
        ...overview,
        snapshot: { ...overview.snapshot },
        manual_sessions: [...(overview.manual_sessions ?? [])],
      })),
      setGodModeEnabled: vi.fn().mockImplementation(async (enabled: boolean) => {
        overview.snapshot.enabled = enabled;
        overview.snapshot.status = enabled ? "running" : "off";
        if (enabled) {
          overview.snapshot.in_flight = [
            {
              task_id: "t1",
              project_id: "p1",
              task_title: "Fix audio session memory leak",
              provider_id: "claude-personal",
              provider_name: "Claude Code (Claude Pro)",
              model: "opus",
              started_at_unix: 1,
              session_id: "sess-god",
              cancelled: false,
            },
          ];
          overview.running = [
            {
              task: overview.snapshot.in_flight[0]!,
              log_path: "~/.kleiber/logs/sess-god.jsonl",
            },
          ];
          overview.queued = [];
        }
        return { ...overview.snapshot };
      }),
      setGodModeLimit: vi.fn().mockImplementation(async (limit: number) => {
        overview.snapshot.max_concurrent = limit;
        return { ...overview.snapshot };
      }),
      stopAllGodMode: vi.fn().mockImplementation(async () => {
        overview.snapshot = {
          ...overview.snapshot,
          status: "off",
          enabled: false,
          in_flight: [],
        };
        overview.running = [];
        return { stopped_tasks: ["t1"], terminated_sessions: ["sess-god"] };
      }),
      suspendGodModeSession: vi
        .fn()
        .mockImplementation(async (sessionId: string) => {
          const found = (overview.manual_sessions ?? []).find(
            (m) => m.session_id === sessionId,
          );
          overview.manual_sessions = (overview.manual_sessions ?? []).filter(
            (m) => m.session_id !== sessionId,
          );
          return {
            id: sessionId,
            project_id: found?.project_id ?? "p1",
            task_id: found?.task_id ?? "t1",
            provider_id: "claude-personal",
            provider_name: found?.provider_name ?? "Claude Code",
            provider_kind: "claude_cli",
            model: found?.model ?? "sonnet",
            effort: "medium",
            mode: "conductor",
            status: "completed",
            allowed_mcps: [],
            estimated_mcp_tokens_saved: 0,
            rtk_enabled: false,
            log_path: "",
            tmux_session: found?.tmux_session ?? null,
            command_preview: "claude",
            started_at_unix: 1,
            finished_at_unix: 2,
            exit_code: 0,
            output_summary: "Suspended from God Mode; click Resume to continue.",
          };
        }),
      answerInputRequest: vi
        .fn()
        .mockImplementation(async (requestId: string, answer: string) => {
          const request = overview.waiting.find((r) => r.id === requestId)!;
          overview.waiting = overview.waiting.filter((r) => r.id !== requestId);
          return { ...request, answer, answered_at_unix: 2 };
        }),
      setProjectGodModeExcluded: vi
        .fn()
        .mockImplementation(async (projectId: string, excluded: boolean) => {
          overview.excluded_project_ids = excluded
            ? [...overview.excluded_project_ids, projectId]
            : overview.excluded_project_ids.filter((id) => id !== projectId);
          return [...overview.excluded_project_ids];
        }),
      onGodModeChanged: vi.fn().mockImplementation(async (cb) => {
        changed = cb;
        return () => {
          changed = null;
        };
      }),
    },
  };
}

function createInMemorySystem(
  godMode: ReturnType<typeof createGodModeFake> = createGodModeFake(),
): SystemPort {
  const projects: Project[] = [
    {
      id: "p1",
      name: "Kona Coach",
      relative_path: "~/Projects/kona",
      kind: "git_repository",
      phase: "prioritized",
    },
    {
      id: "p2",
      name: "UOC Studies",
      relative_path: "~/Docs/uoc",
      kind: "non_code_workspace",
      phase: "queue",
    },
  ];
  const tasks: Task[] = [
    {
      id: "t1",
      project_id: "p1",
      external_code: "k1",
      title: "Fix audio session memory leak",
      description:
        "AVAudioSession observer retains player across background transitions. ".repeat(
          4,
        ),
      status: "awaiting_decision",
      priority: "high",
      complexity: "deep",
      verification_command: "sh .gate",
      depends_on: [],
      blocked_by: "Choose weak ref or teardown",
    },
    {
      id: "t2",
      project_id: "p1",
      external_code: "k2",
      title: "Ship telemetry metrics",
      description: "",
      status: "done",
      priority: "medium",
      complexity: "standard",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    },
  ];
  const sessions: SessionRecord[] = [];
  const memories = new Map<string, string>([
    ["p1", "# MEMORY.md — Kona Coach\n- Ready"],
  ]);
  let currentAppearance = DEFAULT_APPEARANCE;
  let currentLayout = DEFAULT_LAYOUT;
  let currentSettings: AppSettings = {
    dataDir: "~/.kleiber",
    theme: "dark",
    preferredTerminal: "auto",
    maxPrioritizedProjects: 3,
    providers: [
      {
        id: "antigravity",
        display_name: "Antigravity (Google AI Pro)",
        kind: "agy_cli",
        enabled: true,
        available_quota_pct: 91,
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
        available_quota_pct: 18,
        models: {
          light: "sonnet",
          standard: "sonnet",
          deep: "opus",
        },
      },
    ],
    providerRuntime: [
      {
        provider_id: "claude-personal",
        binary: "claude",
        config_dir: "~/.claude-personal",
      },
      {
        provider_id: "antigravity",
        binary: "agy",
        config_dir: null,
      },
    ],
    mcpCatalog: [],
    useRtk: false,
    ntfyTopic: null,
    ntfyServer: "https://ntfy.sh",
    terminalPermissionMode: "ask",
  };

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
          available_quota_pct: 91,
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
          available_quota_pct: 18,
          models: {
            light: "sonnet",
            standard: "sonnet",
            deep: "opus",
          },
        },
      ],
      open_source_mode: true,
    }),
    recommendRouting: vi.fn().mockResolvedValue({
      provider_id: "claude-personal",
      provider_name: "Claude Code (Claude Pro)",
      provider_kind: "claude_cli",
      model: "opus",
      effort: "high",
      reason: "Deep task",
    }),
    listProjects: vi.fn().mockImplementation(async () => [...projects]),
    registerMcpServer: vi.fn().mockImplementation(async (server) => [server]),
    removeMcpServer: vi.fn().mockResolvedValue([]),
    previewConventions: vi.fn().mockResolvedValue([]),
    refreshConventions: vi.fn().mockResolvedValue([]),
    registerProject: vi.fn().mockImplementation(async (cmd) => {
      projects.push(cmd);
      return cmd;
    }),
    onboardWorkspace: vi.fn().mockImplementation(async (req) => {
      const id = req.name.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-");
      const project: Project = {
        id,
        name: req.name.trim(),
        relative_path: req.target_path.trim(),
        kind:
          req.mode === "git_clone"
            ? "git_repository"
            : (req.kind ?? "git_repository"),
        phase: req.phase,
      };
      projects.push(project);
      return {
        project,
        analysis: {
          detected_kind: project.kind,
          is_git_repo: project.kind === "git_repository",
          summary:
            req.mode === "git_clone"
              ? "Cloned repository analyzed by Kleiber."
              : null,
          stack:
            req.mode === "git_clone" ? ["TypeScript", "React"] : [],
          manifests: req.mode === "git_clone" ? ["package.json"] : [],
          git_branch: project.kind === "git_repository" ? "main" : null,
          git_remote: req.repository_url ?? null,
          gate_command: null,
          pointers: ["README.md"],
          has_readme: req.mode === "git_clone",
          has_memory_md: req.bootstrap_memory,
          has_agents_md: false,
        },
        memory_bootstrapped: req.bootstrap_memory,
        steps: [
          {
            stage: "validating",
            label: "Validate workspace settings",
            status: "completed",
            detail: `Validated '${project.name}'`,
          },
          {
            stage: "provisioning",
            label:
              req.mode === "git_clone"
                ? "Clone Git repository"
                : "Set up local directory",
            status: "completed",
            detail: `Ready at ${project.relative_path}`,
          },
        ],
      };
    }),
    pickWorkspaceDirectory: vi.fn().mockResolvedValue("~/Projects/picked"),
    onOnboardingProgress: vi.fn().mockResolvedValue(vi.fn()),
    changeProjectPhase: vi.fn().mockImplementation(async (id, phase) => {
      const p = projects.find((item) => item.id === id)!;
      p.phase = phase;
      return { ...p };
    }),
    listTasks: vi.fn().mockImplementation(async () => [...tasks]),
    createTask: vi.fn().mockImplementation(async (input) => {
      tasks.push(input);
      return input;
    }),
    deleteTask: vi.fn().mockResolvedValue(undefined),
    reorderTasks: vi.fn().mockResolvedValue(undefined),
    removeTaskAttachment: vi.fn().mockImplementation(async (taskId, storedPath) => {
      const task = tasks.find((t) => t.id === taskId)!;
      task.attachments = (task.attachments ?? []).filter(
        (a) => a.stored_path !== storedPath,
      );
      return { ...task };
    }),
    previewImageSources: vi.fn().mockImplementation(async (paths: string[]) =>
      paths.map((path) => ({
        path,
        file_name: path.split("/").pop()!,
        size_bytes: 10,
        data_url: `data:image/png;base64,${path}`,
        error: null,
      })),
    ),
    taskAttachmentPreview: vi.fn().mockResolvedValue("data:image/png;base64,AA=="),
    pickImageFiles: vi.fn().mockResolvedValue([]),
    triageTaskTurn: vi.fn().mockImplementation(async (request) => {
      const id = request.existing_task_id ?? "scoped-dmg-1";
      const existingIdx = tasks.findIndex((t) => t.id === id);
      const task: Task = {
        id,
        project_id: request.project_id,
        external_code: null,
        title: request.existing_task_id
          ? "Signed DMG Release (with v* GitHub tags)"
          : "Signed DMG Release & GitHub Downloads",
        description: request.user_prompt,
        status: "todo",
        priority: "high",
        complexity: "deep",
        verification_command: "sh .gate",
        depends_on: [],
        blocked_by: null,
      };
      if (existingIdx >= 0) {
        tasks[existingIdx] = task;
      } else {
        tasks.push(task);
      }
      return {
        task,
        created: existingIdx < 0,
        provider_name: "Antigravity (Google AI Pro)",
        model: "gemini-4-hydrogen-low",
        assistant_reply:
          "Created the signed DMG task in To Do. Add your Apple Team ID or close this scoping session.",
        follow_up_questions: ["Trigger GitHub Releases on v* tags?"],
        history: [
          ...request.history,
          { role: "user", content: request.user_prompt },
          { role: "assistant", content: "Scoped task on board." },
        ],
      };
    }),
    moveTask: vi.fn().mockImplementation(async (id, status) => {
      const t = tasks.find((item) => item.id === id)!;
      t.status = status;
      return { ...t, worktree_releases: [] };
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
    bootstrapMemory: vi.fn().mockImplementation(async (id) => {
      const content = `# MEMORY.md — Auto-filled\n- Branch: main\n`;
      memories.set(id, content);
      return {
        project_id: id,
        content,
        total_lines: 2,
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
    exportKanban: vi.fn().mockResolvedValue("~/Projects/kona/kanban.md"),
    migrateProjectHandoffs: vi.fn().mockResolvedValue(2),
    prepareTaskLaunch: vi.fn().mockImplementation(async (input) => ({
      project_id: "p1",
      project_name: "Kona Coach",
      working_dir: "~/Projects/kona",
      task_id: input.task_id,
      task_title: "Fix audio session memory leak",
      mode: input.mode,
      recommendation: {
        provider_id: input.provider_override ?? "claude-personal",
        provider_name: "Claude Code (Claude Pro)",
        provider_kind: "claude_cli",
        model: "opus",
        effort: "high",
        reason: "Deep task",
      },
      mcp_selection: {
        selected_servers: input.required_capabilities.length ? ["design"] : [],
        omitted_servers: ["browser"],
        estimated_tokens_saved: 48000,
      },
      context_pack: {
        prompt_markdown: "# Context Pack",
        estimated_tokens: 3420,
        l0_memory_lines: 64,
        warnings: [],
      },
      rtk_enabled: true,
      command_preview: "claude --model opus --strict-mcp-config ...",
    })),
    launchTaskSession: vi.fn().mockImplementation(async (input) => {
      const record: SessionRecord = {
        id: "sess-1",
        project_id: "p1",
        task_id: input.task_id,
        provider_id: input.provider_override ?? "claude-personal",
        provider_name: "Claude Code (Claude Pro)",
        provider_kind: "claude_cli",
        model: "opus",
        effort: "high",
        mode: input.mode,
        status: "running",
        allowed_mcps: [],
        estimated_mcp_tokens_saved: 48000,
        rtk_enabled: true,
        log_path: "~/.kleiber/logs/sess-1.jsonl",
        tmux_session: "kleiber-sess-1",
        command_preview: "claude --model opus",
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
        message: "Launching Claude Code (opus)",
      },
    ]),
    tmuxCapturePane: vi
      .fn()
      .mockResolvedValue("claude> Ready for input https://claude.ai/login\n"),
    tmuxSendKeys: vi.fn().mockResolvedValue(undefined),
    tmuxSendLiteral: vi.fn().mockResolvedValue(undefined),
    tmuxSendSpecialKey: vi.fn().mockResolvedValue(undefined),
    tmuxOpenInTerminal: vi.fn().mockResolvedValue(undefined),
    openExternalUrl: vi.fn().mockResolvedValue(undefined),
    writeClipboardText: vi.fn().mockResolvedValue(undefined),
    checkUpdate: vi.fn().mockResolvedValue({
      available: true,
      current_version: "0.1.1",
      latest_version: "0.1.2",
      notes: "Bug fixes",
    }),
    installUpdate: vi.fn().mockResolvedValue(true),
    ptyAttach: vi.fn().mockResolvedValue(undefined),
    ptyWrite: vi.fn().mockResolvedValue(undefined),
    ptyResize: vi.fn().mockResolvedValue(undefined),
    ptyDetach: vi.fn().mockResolvedValue(undefined),
    onPtyData: vi.fn().mockImplementation(async (cb) => {
      cb("kleiber-sess-1", "claude> live PTY ready\r\n");
      return () => {};
    }),
    onPtyExit: vi.fn().mockImplementation(async () => () => {}),
    onFileDrop: vi.fn().mockImplementation(async () => () => {}),
    onPtyNeedsInput: vi.fn().mockImplementation(async (cb) => {
      cb("kleiber-sess-1", "Permission approval required");
      return () => {};
    }),
    getAppearance: vi.fn().mockImplementation(async () => currentAppearance),
    saveAppearance: vi.fn().mockImplementation(async (next) => {
      currentAppearance = next;
      return next;
    }),
    getLayout: vi.fn().mockImplementation(async () => currentLayout),
    saveLayout: vi.fn().mockImplementation(async (next) => {
      currentLayout = next;
      return next;
    }),
    listSystemFonts: vi
      .fn()
      .mockResolvedValue([{ family: "Menlo", monospaced: true }]),
    getSettings: vi.fn().mockImplementation(async () => currentSettings),
    saveSettings: vi.fn().mockImplementation(async (next: AppSettings) => {
      currentSettings = next;
      return next;
    }),
    checkProvidersReadiness: vi.fn().mockResolvedValue([
      {
        provider_id: "antigravity",
        display_name: "Antigravity (Google AI Pro)",
        state: "ready",
        detail: "Signed in (Antigravity CLI)",
        can_sign_in: true,
      },
      {
        provider_id: "claude-personal",
        display_name: "Claude Code (Claude Pro)",
        state: "sign_in_required",
        detail: "Sign in required (run claude auth login)",
        can_sign_in: true,
      },
    ]),
    ptyAttachSignin: vi.fn().mockResolvedValue("signin-claude-personal"),
    listQuotas: vi.fn().mockResolvedValue([
      {
        provider_id: "antigravity",
        available_pct: 91,
        window_5h_pct: 91,
        window_5h_reset_unix: 0,
        weekly_pct: 96,
        weekly_reset_unix: 0,
        sessions_launched: 2,
        rate_limit_hits: 0,
        last_updated_unix: 1000,
      },
      {
        provider_id: "claude-personal",
        available_pct: 18,
        window_5h_pct: 18,
        window_5h_reset_unix: Math.floor(Date.now() / 1000) + 7200,
        weekly_pct: 74,
        weekly_reset_unix: Math.floor(Date.now() / 1000) + 432000,
        sessions_launched: 5,
        rate_limit_hits: 1,
        last_updated_unix: 1000,
      },
    ]),
    syncLiveQuotas: vi.fn().mockResolvedValue([
      {
        provider_id: "antigravity",
        available_pct: 91,
        window_5h_pct: 91,
        window_5h_reset_unix: 0,
        weekly_pct: 96,
        weekly_reset_unix: 0,
        sessions_launched: 2,
        rate_limit_hits: 0,
        last_updated_unix: 1000,
      },
      {
        provider_id: "claude-personal",
        available_pct: 18,
        window_5h_pct: 18,
        window_5h_reset_unix: Math.floor(Date.now() / 1000) + 7200,
        weekly_pct: 74,
        weekly_reset_unix: Math.floor(Date.now() / 1000) + 432000,
        sessions_launched: 5,
        rate_limit_hits: 1,
        last_updated_unix: 1000,
      },
    ]),
    setProviderQuota: vi
      .fn()
      .mockImplementation(async (providerId, pct, weeklyPct) => ({
        provider_id: providerId,
        available_pct: Math.min(pct, weeklyPct ?? pct),
        window_5h_pct: pct,
        window_5h_reset_unix: 0,
        weekly_pct: weeklyPct ?? pct,
        weekly_reset_unix: 0,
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
        estimated_mcp_tokens_saved: 48000,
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
        handoff_path: "~/Projects/kona/docs/handoffs/t1-failover.md",
        previous_provider: "Claude Code (Claude Pro)",
        new_session: next,
      };
    }),
    verifySessionGate: vi.fn().mockResolvedValue({
      session_id: "sess-1",
      task_id: "t1",
      evaluation: {
        verdict: "passed",
        command: "sh .gate",
        exit_code: 0,
        tail_output: "=== GATE GREEN ===",
      },
      task_closed: true,
      memory_updated: true,
      worktree_releases: [],
    }),
    runAutonomousBatch: vi.fn().mockResolvedValue({
      attempted: 1,
      closed: 1,
      blocked: 0,
      notified: true,
      outcomes: [
        {
          task_id: "t1",
          task_title: "Fix audio session memory leak",
          session_id: "sess-batch-1",
          session_status: "completed",
          verdict: "passed",
          task_closed: true,
          attempts: 1,
          blocked_reason: null,
          worktree_release: null,
        },
        {
          task_id: "t-limited",
          task_title: "Rate limited batch task",
          session_id: "sess-batch-2",
          session_status: "rate_limited",
          verdict: null,
          task_closed: false,
          attempts: 2,
          blocked_reason: "rate limit hit",
        },
      ],
      stopped_reason: "no enabled provider has remaining quota available",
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
    ...godMode.port,
    readLeadThread: vi.fn().mockImplementation(async (projectId: string) => ({
      project_id: projectId,
      thread_path: `~/.kleiber/projects/${projectId}/lead-thread.md`,
      active_provider_id: "claude-personal",
      summary: "Core architecture ready.",
      messages: [],
      raw_markdown: "# Project Lead Thread\n\n## Summary\nCore architecture ready.\n\n## Thread\n",
    })),
    saveLeadThread: vi
      .fn()
      .mockImplementation(async (projectId: string, markdown: string) => ({
        project_id: projectId,
        thread_path: `~/.kleiber/projects/${projectId}/lead-thread.md`,
        active_provider_id: "claude-personal",
        summary: "Saved summary",
        messages: [],
        raw_markdown: markdown,
      })),
    sendLeadMessage: vi.fn().mockImplementation(async (req) => ({
      thread: {
        project_id: req.project_id,
        thread_path: `~/.kleiber/projects/${req.project_id}/lead-thread.md`,
        active_provider_id: "claude-personal",
        summary: "Working on Lead request.",
        messages: [
          {
            id: "u1",
            role: "user",
            timestamp_unix: 100,
            provider_name: null,
            model: null,
            text: req.message,
            spawned_task_ids: [],
            task_id: null,
            session_id: null,
          },
          {
            id: "l1",
            role: "lead",
            timestamp_unix: 101,
            provider_name: "Claude Code (Claude Pro)",
            model: "sonnet",
            text: "Spawned subagent terminal in isolated worktree.",
            spawned_task_ids: ["t1"],
            task_id: null,
            session_id: null,
          },
        ],
        raw_markdown: "# Project Lead Thread\n",
      },
      provider_id: "claude-personal",
      provider_name: "Claude Code (Claude Pro)",
      model: "sonnet",
      failover_notice: null,
      spawned_sessions: [],
      spawn_errors: [],
      action_errors: [],
      worktree_releases: [],
    })),
    failoverLead: vi.fn().mockImplementation(async (projectId: string) => ({
      thread: {
        project_id: projectId,
        thread_path: `~/.kleiber/projects/${projectId}/lead-thread.md`,
        active_provider_id: "antigravity",
        summary: "Core architecture ready.",
        messages: [
          {
            id: "sys-fo",
            role: "system",
            timestamp_unix: 102,
            provider_name: "Antigravity (Google AI Pro)",
            model: "gemini-4-carbon-medium",
            text: "Lead switched from Claude Code to Antigravity using local Markdown memory.",
            spawned_task_ids: [],
            task_id: null,
            session_id: null,
          },
        ],
        raw_markdown: "# Project Lead Thread\n",
      },
      previous_provider_name: "Claude Code (Claude Pro)",
      provider_id: "antigravity",
      provider_name: "Antigravity (Google AI Pro)",
      model: "gemini-4-carbon-medium",
    })),
    reportSubagentToLead: vi
      .fn()
      .mockImplementation(
        async (
          projectId: string,
          taskId: string,
          sessionId: string | null,
          message: string,
        ) => ({
          project_id: projectId,
          thread_path: `~/.kleiber/projects/${projectId}/lead-thread.md`,
          active_provider_id: "claude-personal",
          summary: "Core architecture ready.",
          messages: [
            {
              id: "sub-1",
              role: "subagent_event",
              timestamp_unix: 103,
              provider_name: "Claude Code",
              model: "sonnet",
              text: message,
              spawned_task_ids: [],
              task_id: taskId,
              session_id: sessionId,
            },
          ],
          raw_markdown: "# Project Lead Thread\n",
        }),
      ),
  };
}

async function openTerminalTab(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole("tab", { name: "Terminal" }));
}

async function openReadyQueue(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole("button", { name: /Ready Queue/ }));
}

describe("Kleiber 3-Pane Conductor App", () => {
  it("runs the v0.2.0 conversational Project Lead workspace, failover, terminal sync, local Markdown memory, and unified Inbox", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);

    const composer = await screen.findByRole("textbox", {
      name: "Message Project Lead",
    });
    await user.type(composer, "Audit the audio session leak in parallel");
    await user.click(screen.getByRole("button", { name: "Send ↵" }));
    expect(system.sendLeadMessage).toHaveBeenCalledWith(
      expect.objectContaining({
        project_id: "p1",
        message: "Audit the audio session leak in parallel",
      }),
    );
    expect(
      await screen.findByText(/Spawned subagent terminal in isolated worktree/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Failover Lead/ }));
    expect(system.failoverLead).toHaveBeenCalledWith("p1", null);
    expect(
      await screen.findByText(/Lead switched from Claude Code to Antigravity/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Memory" }));
    await user.click(screen.getByRole("button", { name: "Save thread" }));
    expect(system.saveLeadThread).toHaveBeenCalled();

    await openTerminalTab(user);
    await user.type(
      screen.getByRole("textbox", { name: "Report subagent note to Project Lead" }),
      "Fix verified locally",
    );
    await user.click(screen.getByRole("button", { name: "Sync to Lead" }));
    expect(system.reportSubagentToLead).toHaveBeenCalledWith(
      "p1",
      "t1",
      null,
      "Fix verified locally",
    );

    await user.click(screen.getByRole("button", { name: /Inbox/ }));
    expect(
      await screen.findByRole("heading", { name: "Inbox" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Choose weak ref or teardown/),
    ).toBeInTheDocument();
  });

  it("opens the Done task that was clicked, not another active one", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();
    render(<App system={system} />);

    await screen.findByRole("textbox", { name: "Message Project Lead" });
    await user.click(screen.getByRole("button", { name: /^Done \(/ }));
    await user.click(
      await screen.findByRole("button", { name: /Ship telemetry metrics/ }),
    );
    const inspector = screen.getByRole("complementary", {
      name: "Project Inspector",
    });
    expect(
      await within(inspector).findByText("Ship telemetry metrics"),
    ).toBeInTheDocument();
    expect(
      within(inspector).queryByText("Fix audio session memory leak"),
    ).not.toBeInTheDocument();
  });

  it("gives the message back and reloads the thread when a Lead turn fails", async () => {
    const system = createInMemorySystem();
    vi.mocked(system.sendLeadMessage).mockRejectedValueOnce(
      new Error("claude: not found"),
    );
    const user = userEvent.setup();
    render(<App system={system} />);

    const composer = await screen.findByRole("textbox", {
      name: "Message Project Lead",
    });
    await waitFor(() => expect(system.readLeadThread).toHaveBeenCalledTimes(1));
    await user.type(composer, "Long request");
    await user.click(screen.getByRole("button", { name: "Send ↵" }));

    expect(await screen.findByText(/claude: not found/)).toBeInTheDocument();
    expect(
      screen.getByRole("textbox", { name: "Message Project Lead" }),
    ).toHaveValue("Long request");
    expect(system.readLeadThread).toHaveBeenCalledTimes(2);
  });

  it("keeps each project's Lead conversation to itself while a reply is pending", async () => {
    const system = createInMemorySystem();
    const answer = vi.mocked(system.sendLeadMessage).getMockImplementation()!;
    let release: () => void = () => {};
    vi.mocked(system.sendLeadMessage).mockImplementationOnce(
      async (request) => {
        await new Promise<void>((resolve) => {
          release = resolve;
        });
        return {
          ...(await answer(request)),
          action_errors: ["Could not close t9: unfinished dependencies"],
        };
      },
    );
    const user = userEvent.setup();
    render(<App system={system} />);

    await user.type(
      await screen.findByRole("textbox", { name: "Message Project Lead" }),
      "Slow question",
    );
    await user.click(screen.getByRole("button", { name: "Send ↵" }));
    await user.click(screen.getByRole("button", { name: /parked workspaces/ }));
    await user.click(screen.getByRole("button", { name: /UOC Studies/ }));
    await screen.findByRole("heading", { level: 1, name: "UOC Studies" });
    await user.type(
      screen.getByRole("textbox", { name: "Message Project Lead" }),
      "Other draft",
    );
    expect(screen.getByRole("button", { name: "Send ↵" })).toBeEnabled();

    await act(async () => release());
    expect(
      await screen.findByText(/Could not close t9: unfinished dependencies/),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("textbox", { name: "Message Project Lead" }),
    ).toHaveValue("Other draft");
    expect(
      screen.queryByText(/Spawned subagent terminal in isolated worktree/),
    ).not.toBeInTheDocument();
  });

  it("resolves decisions, launches Conductor tmux, guides via composer, verifies .gate, and runs failover", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await openTerminalTab(user);

    expect(
      await screen.findByText("Choose weak ref or teardown"),
    ).toBeInTheDocument();
    expect(screen.queryByText("k1")).not.toBeInTheDocument();
    expect(await screen.findByText("91% left")).toBeInTheDocument();
    expect(await screen.findByText("96% left")).toBeInTheDocument();
    expect(await screen.findByText(/0 MCP \(-48k tok\)/)).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: /Unblock & Ready/ }),
    );
    await waitFor(() => {
      expect(
        screen.queryByText("Decision Required"),
      ).not.toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "0 MCP" }));
    await user.type(
      screen.getByLabelText("Required MCP capabilities"),
      "design",
    );
    await user.selectOptions(
      screen.getByLabelText("Provider override"),
      "claude-personal",
    );

    await user.click(screen.getByRole("button", { name: "Show full spec" }));
    await user.click(screen.getByRole("button", { name: "Command preview" }));
    expect(
      await screen.findByText(/claude --model opus --strict-mcp-config/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Start Agent" }));
    expect(
      await screen.findByText(/Session launched on Claude Code/),
    ).toBeInTheDocument();
    expect(
      await screen.findByTestId("embedded-pty-terminal"),
    ).toBeInTheDocument();
    expect(
      await screen.findByText(/Input needed · Permission approval required/),
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(system.ptyAttach).toHaveBeenCalled();
    });

    await user.click(screen.getByRole("button", { name: "Open External" }));
    expect(system.tmuxOpenInTerminal).toHaveBeenCalledWith("kleiber-sess-1");

    await user.click(screen.getByRole("button", { name: "Run .gate" }));
    expect(
      await screen.findByText(/Gate passed: task closed and MEMORY\.md updated/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Failover" }));
    expect(
      await screen.findByText(/Failover from Claude Code/),
    ).toBeInTheDocument();
  });

  it("shows release feedback when closing a worktree task from either action", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();
    const path = "~/.kleiber/worktrees/p1/t1";
    const handoff = {
      worktree_path: path,
      branch: "kleiber/t1",
      action: { action: "fast_forward_then_remove" as const },
      merged: false,
      removed: true,
      branch_kept: true,
      summary: "Fast-forward impossible; branch kleiber/t1 kept for a human merge.",
    };
    vi.mocked(system.verifySessionGate).mockResolvedValue({
      ...(await system.verifySessionGate("sess-1")),
      memory_updated: false,
      worktree_releases: [handoff],
    });
    const moved = await system.moveTask("t1", "todo");
    vi.mocked(system.moveTask).mockResolvedValue({
      ...moved,
      worktree_releases: [{
        ...handoff,
        action: { action: "keep", reason: "Worktree has uncommitted changes." },
        removed: false,
        summary: "Worktree has uncommitted changes; kept so no work is lost.",
      }],
    });
    render(<App system={system} />);
    await openTerminalTab(user);
    await user.click(screen.getByRole("button", { name: "Start Agent" }));
    await user.click(await screen.findByRole("button", { name: "Run .gate" }));
    expect(await screen.findByText(/kleiber\/t1 kept for a human merge/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Mark Done" }));
    expect(await screen.findByText(/uncommitted changes.*~\/\.kleiber\/worktrees\/p1\/t1/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Dismiss worktree notice" }));
    expect(screen.queryByText(/kept for a human merge/)).not.toBeInTheDocument();
  });

  it("manages workspaces, MEMORY.md, SKILL.md sync, kanban export, imports, new tasks, and parked list", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await screen.findByRole("textbox", { name: "Message Project Lead" });

    await user.click(screen.getByRole("button", { name: /parked workspaces/ }));
    await user.click(screen.getByRole("button", { name: /UOC Studies/ }));
    await user.click(screen.getByRole("button", { name: /Kona Coach/ }));
    await user.click(screen.getByRole("button", { name: /Inbox/ }));
    await user.click(screen.getByRole("button", { name: /Ready Queue/ }));

    await user.click(screen.getByRole("button", { name: "Orchestrator" }));
    await user.click(screen.getByRole("button", { name: "Conductor" }));
    await user.click(screen.getByRole("button", { name: /Kona Coach/ }));

    await user.click(
      screen.getByRole("button", { name: "New project / workspace" }),
    );
    await user.type(
      screen.getByLabelText("Git repository URL"),
      "https://github.com/org/PaceLoad",
    );
    await user.selectOptions(screen.getByLabelText("Initial phase"), "active");
    await user.click(
      screen.getByRole("button", { name: "Clone & Analyze Workspace" }),
    );
    expect(
      await screen.findByText(/Workspace "PaceLoad" added/),
    ).toBeInTheDocument();
    expect(await screen.findByText("Workspace Ready")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open Workspace" }));

    await user.click(screen.getByRole("button", { name: "+ Task" }));
    await user.type(
      screen.getByLabelText("Semantic task prompt"),
      "Prepare a signed macOS DMG release on GitHub",
    );
    await user.click(screen.getByRole("button", { name: "Scope with Agent" }));
    expect(
      await screen.findByText(/Task created on board · To Do/),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Trigger GitHub Releases on v\* tags/),
    ).toBeInTheDocument();

    await user.type(
      screen.getByLabelText("Semantic task prompt"),
      "Yes, trigger on v* tags",
    );
    await user.click(screen.getByRole("button", { name: "Refine Task" }));
    expect(
      await screen.findByText(/Task refined on board · To Do/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Close Session" }));

    await user.click(screen.getByRole("button", { name: "+ Task" }));
    await user.click(screen.getByRole("button", { name: "Manual" }));
    await user.selectOptions(screen.getByLabelText("Task project"), "p1");
    await user.selectOptions(screen.getByLabelText("Task priority"), "high");
    await user.selectOptions(screen.getByLabelText("Task complexity"), "deep");
    await user.type(
      screen.getByPlaceholderText("Task title..."),
      "Wire CoreML model",
    );
    await user.type(
      screen.getByPlaceholderText("Optional specification or acceptance criteria..."),
      "Verify F1 >= 0.90",
    );
    await user.click(screen.getByRole("button", { name: "Create task" }));
    expect(
      await screen.findByText(/Task "Wire CoreML model" created/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Kona Coach/ }));
    await user.click(screen.getByRole("button", { name: /Wire CoreML model/ }));
    await user.click(screen.getByRole("button", { name: "Pause / Block" }));
    await user.type(
      screen.getByLabelText("Guide Conductor"),
      "Wait for hardware",
    );
    await user.click(screen.getByRole("button", { name: "Send to Conductor" }));
    expect(system.blockTask).toHaveBeenCalled();

    await user.type(
      screen.getByLabelText("Guide Conductor"),
      "Start with baseline metrics",
    );
    await user.click(screen.getByRole("button", { name: "Send to Conductor" }));
    expect(system.launchTaskSession).toHaveBeenCalledWith(
      expect.objectContaining({
        initial_message: "Start with baseline metrics",
      }),
    );

    await user.click(screen.getByRole("tab", { name: /Tasks/ }));
    await user.click(
      within(screen.getByLabelText("Project Inspector")).getByRole("button", {
        name: /^Fix audio session memory leak/,
      }),
    );
    await user.click(screen.getByRole("button", { name: "Mark Done" }));
    expect(system.moveTask).toHaveBeenCalled();

    await user.click(screen.getByRole("tab", { name: /Tasks/ }));
    await user.click(screen.getByRole("button", { name: "Workspace tools" }));
    await user.selectOptions(
      screen.getByLabelText("Phase of Kona Coach"),
      "active",
    );
    expect(system.changeProjectPhase).toHaveBeenCalledWith("p1", "active");

    await user.click(screen.getByRole("button", { name: "Auto-fill from repo" }));
    expect(
      await screen.findByText(/MEMORY\.md auto-filled from repository/),
    ).toBeInTheDocument();

    const editor = await screen.findByLabelText("MEMORY.md editor");
    await user.type(editor, "\n- Updated");
    await user.click(screen.getByRole("button", { name: "Save MEMORY.md" }));
    expect(await screen.findByText(/MEMORY\.md saved/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Sync SKILL.md" }));
    expect(
      await screen.findByText(/Synced 4 portable skills/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Export kanban.md" }));
    expect(await screen.findByText(/Kanban exported/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Migrate handoffs" }));
    expect(await screen.findByText(/Moved 2 handoffs/)).toBeInTheDocument();

    await user.selectOptions(
      screen.getByLabelText("Import format"),
      "markdown_kanban",
    );
    await user.type(
      screen.getByPlaceholderText("~/Projects/demo/FEATURES.json"),
      "~/Projects/kona/FEATURES.json",
    );
    await user.click(screen.getByRole("button", { name: "Import" }));
    expect(
      await screen.findByText(/2 imported, 1 duplicates skipped/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Close" }));
  });

  it("resets quotas, navigates with Cmd+K, switches tabs, and runs Orchestrator insights", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();

    render(<App system={system} />);
    await screen.findByRole("textbox", { name: "Message Project Lead" });

    await user.click(
      screen.getByRole("button", { name: "Sync live quotas" }),
    );
    expect(
      await screen.findByText(/Live quotas synced from connected CLIs/),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Dismiss notice" }));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();

    await user.click(
      screen.getByRole("button", {
        name: "Reset quota for Claude Code (Claude Pro)",
      }),
    );
    expect(
      await screen.findByText(/Quotas reset to 100% for claude-personal/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Done \(1\)/ }));
    expect(
      (await screen.findAllByText("Ship telemetry metrics")).length,
    ).toBeGreaterThanOrEqual(1);

    await user.keyboard("{Meta>}k{/Meta}");
    expect(
      await screen.findByRole("dialog", { name: "Command Palette" }),
    ).toBeInTheDocument();
    await user.type(
      screen.getByLabelText("Command Palette search"),
      "Orchestrator",
    );
    await user.click(
      screen.getByRole("button", { name: /Go to Orchestrator/ }),
    );

    expect(await screen.findByText("67% green")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Batch project scope"), "p1");
    await user.selectOptions(screen.getByLabelText("Batch max tasks"), "3");
    await user.click(
      screen.getByRole("button", { name: "Run Autonomous Batch" }),
    );
    expect(
      await screen.findByText(/Autonomous batch complete: 1\/1 closed green/),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Rate limited batch task").parentElement,
    ).toHaveTextContent("Rate limited batch task — Rate Limited (2 attempts)");
    expect(
      screen.getByText(/Stopped early: no enabled provider/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Analyze Telemetry" }));
    expect(
      await screen.findByText(/Telemetry analyzed: 0 new proposal/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(
      await screen.findByText(/Proposal "Record clippy guardrail" dismissed/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Approve" }));
    expect(
      await screen.findByText(/Proposal "Record clippy guardrail" approved/),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "⌘K" }));
    await user.keyboard("{Escape}");
    expect(
      screen.queryByRole("dialog", { name: "Command Palette" }),
    ).not.toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: /Settings & Subscriptions/ }),
    );
    expect(
      await screen.findByRole("dialog", { name: "Settings" }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Appearance" }));
    await user.click(screen.getByRole("button", { name: "Light" }));
    await user.click(screen.getByRole("tab", { name: "Providers" }));
    await user.click(screen.getByRole("button", { name: "Re-check Status" }));
    expect(
      await screen.findByText(/Provider authentication status refreshed/),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", {
        name: "Sign in to Claude Code (Claude Pro)",
      }),
    );
    await waitFor(() => {
      expect(system.ptyAttachSignin).toHaveBeenCalledWith(
        "claude-personal",
        expect.any(Number),
        expect.any(Number),
      );
    });
    await user.click(screen.getByRole("button", { name: /Done & Re-check/ }));
    await user.click(screen.getByRole("tab", { name: "Updates" }));
    await user.click(screen.getByRole("button", { name: "Check for Updates" }));
    expect(
      await screen.findByText(/Kleiber v0\.1\.2 is available/),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: "Download & Restart" }),
    );
    expect(system.installUpdate).toHaveBeenCalled();

    await user.click(screen.getByRole("tab", { name: "General" }));
    await user.selectOptions(
      screen.getByLabelText("Preferred external terminal"),
      "iterm",
    );
    await user.click(screen.getByRole("tab", { name: "Providers" }));
    await user.click(
      screen.getByRole("button", {
        name: "Disconnect Claude Code (Claude Pro)",
      }),
    );
    await user.click(screen.getByRole("button", { name: "+ Connect Provider" }));
    await user.selectOptions(
      screen.getByLabelText("New provider preset"),
      "open_ai_compatible_api",
    );
    await user.clear(screen.getByLabelText("New provider name"));
    await user.type(
      screen.getByLabelText("New provider name"),
      "OpenRouter Personal",
    );
    await user.click(screen.getByRole("button", { name: "Add Provider" }));
    expect(await screen.findByText("OpenRouter Personal")).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Remove OpenRouter Personal" }),
    );
    await user.clear(
      screen.getByLabelText("5h quota for Antigravity (Google AI Pro)"),
    );
    await user.type(
      screen.getByLabelText("5h quota for Antigravity (Google AI Pro)"),
      "65",
    );
    await user.clear(
      screen.getByLabelText("Weekly quota for Antigravity (Google AI Pro)"),
    );
    await user.type(
      screen.getByLabelText("Weekly quota for Antigravity (Google AI Pro)"),
      "80",
    );
    await user.click(
      screen.getByRole("button", {
        name: "Sync quota for Antigravity (Google AI Pro)",
      }),
    );
    expect(
      await screen.findByText(/Synced antigravity: 65% \(5h\) · 80% \(weekly\)/),
    ).toBeInTheDocument();

    await user.type(
      screen.getByLabelText("Binary for Antigravity (Google AI Pro)"),
      " ",
    );
    await user.click(screen.getByRole("button", { name: "Save Settings" }));
    expect(
      await screen.findByText(/Settings saved to ~\/\.kleiber\/config\.json/),
    ).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(system.saveAppearance).toHaveBeenCalledWith(
      expect.objectContaining({
        ui: expect.objectContaining({ themeMode: "light" }),
      }),
    );
  });

  it("saves an MCP server from Settings without closing or resetting it", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();
    render(<App system={system} />);
    await user.click(
      await screen.findByRole("button", { name: /Settings & Subscriptions/ }),
    );
    await user.selectOptions(
      await screen.findByLabelText("Preferred external terminal"),
      "warp",
    );
    await user.click(screen.getByRole("tab", { name: "MCP servers" }));
    await user.click(screen.getByRole("button", { name: "+ Add server" }));
    await user.type(screen.getByLabelText("Server name"), "tracker");
    await user.type(
      screen.getByLabelText("Capabilities that request it"),
      "issues",
    );
    await user.click(screen.getByRole("button", { name: "Save server" }));
    expect(await screen.findByText("On request: issues")).toBeInTheDocument();
    expect(screen.getByLabelText("Preferred external terminal")).toHaveValue(
      "warp",
    );
    await user.click(screen.getByRole("button", { name: "Remove tracker" }));
    await user.click(screen.getByRole("button", { name: "Confirm removal" }));
    expect(system.removeMcpServer).toHaveBeenCalledWith("tracker");
    expect(
      await screen.findByText("No servers in the catalog."),
    ).toBeInTheDocument();
  });

  it("refreshes conventions through Settings only after a preview", async () => {
    const system = createInMemorySystem();
    const report = {
      project_id: "p1",
      project_name: "Demo project",
      status: "outdated",
      detail: "Version 1 → 2",
    };
    system.previewConventions = vi.fn().mockResolvedValue([report]);
    system.refreshConventions = vi.fn().mockResolvedValue([{ ...report, status: "refreshed" }]);
    const user = userEvent.setup();
    render(<App system={system} />);
    await user.click(await screen.findByRole("button", { name: /Settings & Subscriptions/ }));
    await user.click(await screen.findByRole("tab", { name: "Conventions" }));
    expect(system.previewConventions).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Preview refresh" }));
    expect(await screen.findByText("Demo project")).toBeVisible();
    expect(system.refreshConventions).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Refresh Demo project" }));
    expect(await screen.findByText("Refreshed")).toBeVisible();
    expect(system.refreshConventions).toHaveBeenCalledWith(["p1"]);
    expect(system.saveSettings).not.toHaveBeenCalled();
  });

  it("displays an alert when core communication fails with Error or Tauri string", async () => {
    const system = createInMemorySystem();
    system.getHealth = vi.fn().mockRejectedValue("Backend string error");

    render(<App system={system} />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Backend string error",
    );
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Dismiss error" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("does not attach PTY for completed historical sessions and allows launching a fresh session", async () => {
    const system = createInMemorySystem();
    system.listSessions = vi.fn().mockResolvedValue([
      {
        id: "sess-old",
        project_id: "p1",
        task_id: "t1",
        provider_id: "claude-personal",
        provider_name: "Claude Code (Claude Pro)",
        provider_kind: "claude_cli",
        model: "sonnet",
        effort: "medium",
        mode: "conductor",
        status: "completed",
        allowed_mcps: [],
        estimated_mcp_tokens_saved: 38000,
        rtk_enabled: false,
        log_path: "~/.kleiber/logs/sess-old.jsonl",
        tmux_session: "kleiber-sess-old",
        command_preview: "claude",
        started_at_unix: 1000,
        finished_at_unix: 2000,
        exit_code: 0,
        output_summary: "Previous tmux session ended.",
      },
    ]);

    const user = userEvent.setup();
    render(<App system={system} />);
    await openTerminalTab(user);
    expect(
      await screen.findByText(/Previous tmux session ended/),
    ).toBeInTheDocument();
    expect(
      screen.queryByTestId("embedded-pty-terminal"),
    ).not.toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Start Agent" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Resume" })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Run .gate" }),
    ).toBeInTheDocument();
    expect(system.ptyAttach).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Resume" }));
    expect(system.launchTaskSession).toHaveBeenCalledWith(
      expect.objectContaining({
        task_id: "t1",
        mode: "conductor",
        provider_override: null,
        resume: true,
      }),
    );
  });

  it("shows the images attached to the active task and removes one", async () => {
    const system = createInMemorySystem();
    const listTasks = system.listTasks.bind(system);
    let attached = [
      {
        file_name: "bug.png",
        mime_type: "image/png",
        size_bytes: 2048,
        stored_path: "t1/01-bug.png",
      },
    ];
    system.listTasks = vi.fn(async (filter) =>
      (await listTasks(filter)).map((t) =>
        t.id === "t1" ? { ...t, attachments: attached } : t,
      ),
    );
    system.removeTaskAttachment = vi.fn(async (taskId: string) => {
      attached = [];
      return (await system.listTasks({
        project_id: null,
        status: null,
        priority: null,
        prioritized_only: false,
      }))!.find((t) => t.id === taskId)!;
    });

    const user = userEvent.setup();
    render(<App system={system} />);
    await openTerminalTab(user);
    expect(await screen.findByAltText("bug.png")).toHaveAttribute(
      "src",
      "data:image/png;base64,AA==",
    );
    expect(system.taskAttachmentPreview).toHaveBeenCalledWith(
      "t1",
      "t1/01-bug.png",
    );

    await user.click(screen.getByRole("button", { name: "Remove bug.png" }));
    expect(system.removeTaskAttachment).toHaveBeenCalledWith(
      "t1",
      "t1/01-bug.png",
    );
    await waitFor(() =>
      expect(screen.queryByAltText("bug.png")).not.toBeInTheDocument(),
    );
  });

  it("deletes the active task after a confirmation", async () => {
    const system = createInMemorySystem();
    let deleted: string | null = null;
    const listTasks = system.listTasks.bind(system);
    system.listTasks = vi.fn(async (filter) =>
      (await listTasks(filter)).filter((t) => t.id !== deleted),
    );
    system.deleteTask = vi.fn(async (id: string) => {
      deleted = id;
    });

    render(<App system={system} />);
    const user = userEvent.setup();
    await openTerminalTab(user);
    await user.click(await screen.findByRole("button", { name: "Delete task" }));
    expect(system.deleteTask).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Keep task" }));
    expect(screen.getByRole("button", { name: "Delete task" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Delete task" }));
    await user.click(screen.getByRole("button", { name: "Confirm delete" }));
    expect(system.deleteTask).toHaveBeenCalledTimes(1);
    const removed = (system.deleteTask as ReturnType<typeof vi.fn>).mock.calls[0]![0];
    expect(await screen.findByText("Task deleted.")).toBeInTheDocument();
    expect(deleted).toBe(removed);
  });

  it("explains that images go with the task and surfaces a refused delete", async () => {
    const system = createInMemorySystem();
    const listTasks = system.listTasks.bind(system);
    system.listTasks = vi.fn(async (filter) =>
      (await listTasks(filter)).map((t) =>
        t.id === "t1"
          ? {
              ...t,
              attachments: [
                { file_name: "bug.png", mime_type: "image/png", size_bytes: 1, stored_path: "t1/01-bug.png" },
              ],
            }
          : t,
      ),
    );
    system.deleteTask = vi.fn().mockRejectedValue("task 't1' has a running session");

    render(<App system={system} />);
    const user = userEvent.setup();
    await openTerminalTab(user);
    await user.click(await screen.findByRole("button", { name: "Delete task" }));
    expect(screen.getByText(/and its images/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Confirm delete" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("running session");
  });

  it("reopens a session on an exhausted provider and points to Failover", async () => {
    const system = createInMemorySystem();
    const ended = {
      id: "sess-old",
      project_id: "p1",
      task_id: "t1",
      provider_id: "claude-personal",
      provider_name: "Claude Code (Claude Pro)",
      provider_kind: "claude_cli" as const,
      model: "sonnet",
      effort: "medium" as const,
      mode: "conductor" as const,
      status: "rate_limited" as const,
      allowed_mcps: [],
      estimated_mcp_tokens_saved: 0,
      rtk_enabled: false,
      log_path: "~/.kleiber/logs/sess-old.jsonl",
      tmux_session: null,
      command_preview: "claude",
      started_at_unix: 1000,
      finished_at_unix: 2000,
      exit_code: null,
      output_summary: "Usage limit reached.",
    };
    system.listSessions = vi.fn().mockResolvedValue([ended]);
    system.listQuotas = vi.fn().mockResolvedValue([
      {
        provider_id: "claude-personal",
        available_pct: 0,
        window_5h_pct: 0,
        window_5h_reset_unix: 0,
        weekly_pct: 50,
        weekly_reset_unix: 0,
        sessions_launched: 1,
        rate_limit_hits: 1,
        last_updated_unix: 2000,
      },
    ]);
    system.launchTaskSession = vi
      .fn()
      .mockResolvedValue({ ...ended, id: "sess-new", status: "running" });

    render(<App system={system} />);
    const user = userEvent.setup();
    await openTerminalTab(user);
    await user.click(await screen.findByRole("button", { name: "Resume" }));

    expect(
      await screen.findByText(/no quota left\. Use Failover/),
    ).toBeInTheDocument();
  });

  it("shows blocking loading spinner, locks action buttons while Run .gate is executing, and keeps Mark Done accessible on live sessions", async () => {
    const system = createInMemorySystem();
    let resolveGate!: (val: {
      session_id: string;
      task_id: string;
      evaluation: {
        verdict: "passed";
        command: string;
        exit_code: number;
        tail_output: string;
      };
      task_closed: boolean;
      memory_updated: boolean;
      worktree_releases: [];
    }) => void;
    system.verifySessionGate = vi.fn().mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveGate = resolve;
        }),
    );

    const user = userEvent.setup();
    render(<App system={system} />);
    await openTerminalTab(user);
    await screen.findByText("Choose weak ref or teardown");

    await user.click(screen.getByRole("button", { name: "Start Agent" }));
    expect(
      await screen.findByTestId("embedded-pty-terminal"),
    ).toBeInTheDocument();

    // Mark Done must remain visible even while an interactive tmux session is running.
    expect(
      screen.getByRole("button", { name: "Mark Done" }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Run .gate" }));

    // Blocking overlay and disabled locked buttons prevent duplicate clicks while gate executes.
    const overlay = await screen.findByTestId("busy-overlay");
    expect(overlay).toHaveTextContent(/Running \.gate/i);
    expect(
      screen.getByRole("button", { name: /Running \.gate/i }),
    ).toBeDisabled();
    expect(screen.getByRole("button", { name: "Mark Done" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Failover" })).toBeDisabled();
    expect(system.verifySessionGate).toHaveBeenCalledTimes(1);

    resolveGate({
      session_id: "sess-1",
      task_id: "t1",
      evaluation: {
        verdict: "passed",
        command: "sh .gate",
        exit_code: 0,
        tail_output: "ALL GREEN",
      },
      task_closed: true,
      memory_updated: true,
      worktree_releases: [],
    });

    await waitFor(() => {
      expect(screen.queryByTestId("busy-overlay")).not.toBeInTheDocument();
    });
    expect(
      await screen.findByText(/Gate passed: task closed and MEMORY\.md updated/),
    ).toBeInTheDocument();
  });

  it("supports multiple concurrent Conductor sessions in one project with tabs, shared-tree notice, isolated switching, and background events", async () => {
    const system = createInMemorySystem();
    const tasks: Task[] = [
      {
        id: "t1",
        project_id: "p1",
        external_code: "k1",
        title: "Fix audio leak",
        description: "Fix leak in player",
        status: "todo",
        priority: "high",
        complexity: "deep",
        verification_command: "sh .gate",
        depends_on: [],
        blocked_by: null,
      },
      {
        id: "t2",
        project_id: "p1",
        external_code: "k2",
        title: "Wire CoreML model",
        description: "Add inference pipeline",
        status: "todo",
        priority: "medium",
        complexity: "standard",
        verification_command: "sh .gate",
        depends_on: [],
        blocked_by: null,
      },
      {
        id: "t3",
        project_id: "p2",
        external_code: "u1",
        title: "Draft UOC outline",
        description: "",
        status: "todo",
        priority: "low",
        complexity: "light",
        verification_command: null,
        depends_on: [],
        blocked_by: null,
      },
    ];
    const sessions: SessionRecord[] = [];
    const needsInputHandlers: Array<(session: string, reason: string) => void> = [];
    const exitHandlers: Array<(session: string) => void> = [];

    system.listTasks = vi.fn().mockImplementation(async () => [...tasks]);
    system.listSessions = vi.fn().mockImplementation(async () => [...sessions]);
    system.onPtyNeedsInput = vi.fn().mockImplementation(async (cb) => {
      needsInputHandlers.push(cb);
      return () => {};
    });
    system.onPtyExit = vi.fn().mockImplementation(async (cb) => {
      exitHandlers.push(cb);
      return () => {};
    });
    system.onPtyData = vi.fn().mockImplementation(async () => () => {});

    let seq = 0;
    system.launchTaskSession = vi.fn().mockImplementation(async (input) => {
      seq += 1;
      const isSecond = input.task_id === "t2";
      const record: SessionRecord = {
        id: `sess-${seq}`,
        project_id: "p1",
        task_id: input.task_id,
        provider_id: isSecond ? "antigravity" : "claude-personal",
        provider_name: isSecond
          ? "Antigravity (Google AI Pro)"
          : "Claude Code (Claude Pro)",
        provider_kind: isSecond ? "agy_cli" : "claude_cli",
        model: isSecond ? "gemini-4-carbon-medium" : "opus",
        effort: isSecond ? "medium" : "high",
        mode: input.mode,
        status: "running",
        allowed_mcps: [],
        estimated_mcp_tokens_saved: 48000,
        rtk_enabled: true,
        log_path: `~/.kleiber/logs/sess-${seq}.jsonl`,
        tmux_session: `kleiber-sess-${seq}`,
        command_preview: isSecond ? "agy" : "claude",
        started_at_unix: 1000 + seq * 10,
        finished_at_unix: null,
        exit_code: null,
        output_summary: "Active in tmux",
      };
      const task = tasks.find((t) => t.id === input.task_id);
      if (task) task.status = "in_progress";
      sessions.push(record);
      return record;
    });

    system.verifySessionGate = vi.fn().mockImplementation(async (sessionId) => {
      const s = sessions.find((item) => item.id === sessionId)!;
      s.status = "completed";
      const t = tasks.find((item) => item.id === s.task_id)!;
      t.status = "done";
      return {
        session_id: sessionId,
        task_id: s.task_id,
        evaluation: {
          verdict: "passed",
          command: "sh .gate",
          exit_code: 0,
          tail_output: "GREEN",
        },
        task_closed: true,
        memory_updated: true,
        worktree_releases: [],
      };
    });

    const user = userEvent.setup();
    render(<App system={system} />);
    await openTerminalTab(user);

    // Launch first Conductor session on t1.
    expect(await screen.findByText("Fix leak in player")).toBeInTheDocument();
    expect(
      screen.queryByTestId("shared-working-tree-notice"),
    ).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Start Agent" }));
    await waitFor(() => {
      expect(system.ptyAttach).toHaveBeenCalledWith(
        "kleiber-sess-1",
        expect.any(Number),
        expect.any(Number),
      );
    });

    // Switch to t2 in the same project: non-blocking shared working-tree notice appears before launch,
    // and t1's PTY view detaches without killing tmux.
    await user.click(screen.getByRole("tab", { name: /Tasks/ }));
    await user.click(screen.getByRole("button", { name: /Wire CoreML model/ }));
    expect(
      await screen.findByTestId("shared-working-tree-notice"),
    ).toHaveTextContent(/isolated git worktree on branch kleiber\/t2/i);
    expect(system.ptyDetach).toHaveBeenCalledWith("kleiber-sess-1");

    const startBtn = screen.getByRole("button", { name: "Start Agent" });
    expect(startBtn).toBeEnabled();
    await user.click(startBtn);

    await waitFor(() => {
      expect(system.ptyAttach).toHaveBeenCalledWith(
        "kleiber-sess-2",
        expect.any(Number),
        expect.any(Number),
      );
    });

    // Terminal switcher lists both live sessions labelled with task, provider, and model.
    const tablist = await screen.findByRole("tablist", {
      name: "Live terminal sessions",
    });
    const tabs = within(tablist).getAllByRole("tab");
    expect(tabs).toHaveLength(2);
    expect(tabs[0]).toHaveTextContent("Fix audio leak");
    expect(tabs[0]).toHaveTextContent("Claude Code");
    expect(tabs[0]).toHaveTextContent("opus");
    expect(tabs[0]).toHaveAttribute("aria-selected", "false");
    expect(tabs[1]).toHaveTextContent("Wire CoreML model");
    expect(tabs[1]).toHaveTextContent("Antigravity");
    expect(tabs[1]).toHaveTextContent("gemini-4-carbon-medium");
    expect(tabs[1]).toHaveAttribute("aria-selected", "true");

    // Needs-input event arrives for hidden tab 1 (kleiber-sess-1) while tab 2 is visible.
    act(() => {
      for (const h of needsInputHandlers) {
        h("kleiber-sess-1", "Permission approval required");
      }
    });
    expect(tabs[0]).toHaveAttribute("data-tab-state", "needs_input");
    expect(tabs[1]).toHaveAttribute("data-tab-state", "live");
    expect(
      screen.queryByText(/Input needed · Permission approval required/),
    ).not.toBeInTheDocument();

    // Selecting tab 1 detaches tab 2 and reattaches tab 1, showing its input-needed banner.
    await user.click(tabs[0]!);
    await waitFor(() => {
      expect(system.ptyDetach).toHaveBeenCalledWith("kleiber-sess-2");
      expect(system.ptyAttach).toHaveBeenLastCalledWith(
        "kleiber-sess-1",
        expect.any(Number),
        expect.any(Number),
      );
    });
    expect(
      await screen.findByText(/Input needed · Permission approval required/),
    ).toBeInTheDocument();

    // Exit event arrives for hidden tab 2 (kleiber-sess-2) while tab 1 is visible.
    act(() => {
      for (const h of exitHandlers) {
        h("kleiber-sess-2");
      }
    });
    await waitFor(() => {
      const updatedTabs = within(
        screen.getByRole("tablist", { name: "Live terminal sessions" }),
      ).getAllByRole("tab");
      expect(updatedTabs[1]).toHaveAttribute("data-tab-state", "exited");
      expect(updatedTabs[0]).toHaveAttribute("data-tab-state", "needs_input");
    });

    // Switching projects detaches tab 1; switching back reattaches tab 1.
    await user.click(screen.getByRole("button", { name: /parked workspaces/ }));
    await user.click(screen.getByRole("button", { name: /UOC Studies/ }));
    await waitFor(() => {
      expect(system.ptyDetach).toHaveBeenCalledWith("kleiber-sess-1");
    });
    await user.click(screen.getByRole("button", { name: /Kona Coach/ }));
    await openTerminalTab(user);
    await waitFor(() => {
      expect(system.ptyAttach).toHaveBeenLastCalledWith(
        "kleiber-sess-1",
        expect.any(Number),
        expect.any(Number),
      );
    });

    // Verifying tab 1 closes only sess-1 and leaves sess-2 intact in sessions list.
    await user.click(screen.getByRole("button", { name: "Run .gate" }));
    expect(system.verifySessionGate).toHaveBeenCalledWith("sess-1");
    await waitFor(() => {
      expect(sessions.find((s) => s.id === "sess-1")!.status).toBe("completed");
      expect(sessions.find((s) => s.id === "sess-2")!.status).toBe("running");
    });
  });

  it("runs God Mode from the header, Cmd+K and its view: toggle, limit, answers, opt-out, log links and stop all", async () => {
    const godMode = createGodModeFake();
    const system = createInMemorySystem(godMode);
    const user = userEvent.setup();
    render(<App system={system} />);

    const indicator = await screen.findByTestId("god-mode-indicator");
    expect(indicator).toHaveTextContent("God Mode off");

    // Header indicator opens the God Mode view.
    await user.click(indicator);
    expect(
      await screen.findByRole("region", { name: "Queued God Mode tasks" }),
    ).toHaveTextContent("Fix audio session memory leak");
    expect(
      screen.getByRole("region", { name: "Tasks waiting for input" }),
    ).toHaveTextContent("Which storage backend?");
    expect(
      screen.getByRole("region", { name: "God Mode projects" }),
    ).toHaveTextContent("results go to human review");

    // Answer a pending question: the task is re-queued.
    await user.type(
      screen.getByRole("textbox", { name: "Answer for t9" }),
      "Use SQLite",
    );
    await user.click(screen.getByRole("button", { name: "Answer & Re-queue" }));
    expect(system.answerInputRequest).toHaveBeenCalledWith(
      "input-t9-1",
      "Use SQLite",
    );
    expect(
      await screen.findByText(/t9 is back in the God Mode queue/),
    ).toBeInTheDocument();
    expect(await screen.findByText("No questions pending.")).toBeInTheDocument();

    // Per-project opt-out.
    await user.click(
      screen.getByRole("checkbox", { name: "Exclude UOC Studies from God Mode" }),
    );
    expect(system.setProjectGodModeExcluded).toHaveBeenCalledWith("p2", true);
    expect(
      await screen.findByRole("checkbox", {
        name: "Exclude UOC Studies from God Mode",
      }),
    ).toBeChecked();
    await user.click(
      screen.getByRole("checkbox", { name: "Exclude UOC Studies from God Mode" }),
    );
    expect(await screen.findByText(/UOC Studies is back in God Mode/)).toBeInTheDocument();

    // Concurrency limit.
    await user.selectOptions(
      screen.getByRole("combobox", { name: "God Mode concurrency limit" }),
      "3",
    );
    expect(system.setGodModeLimit).toHaveBeenCalledWith(3);
    expect(await screen.findByText(/limit set to 3/)).toBeInTheDocument();

    // Turn it on from Cmd+K; the indicator and running list follow.
    await user.keyboard("{Meta>}k{/Meta}");
    await user.type(
      await screen.findByRole("textbox", { name: "Command Palette search" }),
      "turn god mode on",
    );
    await user.click(await screen.findByText("Turn God Mode on"));
    expect(system.setGodModeEnabled).toHaveBeenCalledWith(true);
    await waitFor(() =>
      expect(screen.getByTestId("god-mode-indicator")).toHaveTextContent(
        "God Mode 1/3",
      ),
    );
    const running = screen.getByRole("region", { name: "Running God Mode tasks" });
    expect(running).toHaveTextContent("Claude Code (Claude Pro) (opus)");

    // Backend status events refresh the view.
    act(() => godMode.emitChanged());
    await waitFor(() =>
      expect(system.getGodModeOverview).toHaveBeenCalledTimes(7),
    );

    // Kill switch from Cmd+K.
    await user.keyboard("{Meta>}k{/Meta}");
    await user.type(
      await screen.findByRole("textbox", { name: "Command Palette search" }),
      "stop all",
    );
    await user.click(await screen.findByText("Stop all God Mode sessions"));
    expect(system.stopAllGodMode).toHaveBeenCalled();
    expect(await screen.findByText(/1 session\(s\) terminated/)).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByTestId("god-mode-indicator")).toHaveTextContent(
        "God Mode off",
      ),
    );

    // Turning on from the view, then off again, then opening a session log link.
    await user.click(screen.getByRole("button", { name: "Turn God Mode On" }));
    await user.click(
      await screen.findByRole("button", { name: "Turn God Mode Off" }),
    );
    expect(system.setGodModeEnabled).toHaveBeenLastCalledWith(false);
    expect(await screen.findByText(/God Mode is off/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Stop All" }));
    await user.click(screen.getByRole("button", { name: "Turn God Mode On" }));
    await user.click(
      await screen.findByRole("button", { name: "Open session log" }),
    );
    // The session log link leaves God Mode for the task's project stage.
    await waitFor(() =>
      expect(
        screen.queryByRole("region", { name: "Running God Mode tasks" }),
      ).not.toBeInTheDocument(),
    );
    expect(
      (await screen.findAllByText("Fix audio session memory leak")).length,
    ).toBeGreaterThanOrEqual(1);
  });

  it("surfaces God Mode action failures without breaking the app", async () => {
    const godMode = createGodModeFake();
    godMode.port.setGodModeEnabled.mockRejectedValueOnce("no providers");
    godMode.port.getGodModeOverview.mockRejectedValueOnce(new Error("boot"));
    const system = createInMemorySystem(godMode);
    const user = userEvent.setup();
    render(<App system={system} />);

    await user.click(await screen.findByTestId("god-mode-indicator"));
    await user.click(
      await screen.findByRole("button", { name: "Turn God Mode On" }),
    );
    expect(await screen.findByText(/no providers/)).toBeInTheDocument();
  });

  it("displays open manual sessions in God Mode with Run .gate, Suspend, Mark Done, and Answer & Send", async () => {
    const godMode = createGodModeFake({
      manual_sessions: [
        {
          session_id: "sess-man-1",
          task_id: "t1",
          task_title: "Fix audio session memory leak",
          project_id: "p1",
          provider_name: "Claude Code",
          model: "sonnet",
          tmux_session: "kleiber-t1",
          activity: "idle_at_prompt",
          occupies_slot: false,
          summary: "All tests pass and sh .gate exited 0.",
          started_at_unix: 100,
        },
      ],
      manual_active_count: 1,
      waiting: [
        {
          id: "input-t1-2",
          task_id: "t1",
          project_id: "p1",
          kind: "decision_required",
          reason: "Manual session is idle and asking for your decision.",
          question: "Should I cut release v0.1.28?",
          answer: null,
          created_at_unix: 2,
          answered_at_unix: null,
        },
      ],
    });
    const system = createInMemorySystem(godMode);
    const user = userEvent.setup();
    render(<App system={system} />);

    await user.click(await screen.findByTestId("god-mode-indicator"));
    const manualSection = await screen.findByRole("region", {
      name: "Open manual sessions",
    });
    expect(manualSection).toHaveTextContent("Idle at prompt");
    expect(manualSection).toHaveTextContent("idle · free");
    expect(manualSection).toHaveTextContent("sh .gate exited 0");

    // Live manual request uses Answer & Send.
    await user.type(
      screen.getByRole("textbox", { name: "Answer for t1" }),
      "Yes, release it",
    );
    await user.click(screen.getByRole("button", { name: "Answer & Send" }));
    expect(system.answerInputRequest).toHaveBeenCalledWith(
      "input-t1-2",
      "Yes, release it",
    );
    expect(
      await screen.findByText(/Answer sent directly to the live terminal/),
    ).toBeInTheDocument();

    // Run .gate and Mark Done from the manual session row.
    await user.click(
      within(manualSection).getByRole("button", { name: "Run .gate" }),
    );
    expect(system.verifySessionGate).toHaveBeenCalledWith("sess-man-1");

    await user.click(
      within(manualSection).getByRole("button", { name: "Mark Done" }),
    );
    expect(system.moveTask).toHaveBeenCalledWith("t1", "done");

    await user.click(
      within(manualSection).getByRole("button", { name: "Suspend" }),
    );
    expect(system.suspendGodModeSession).toHaveBeenCalledWith("sess-man-1");
    expect(
      await screen.findByText(/Session suspended for t1/),
    ).toBeInTheDocument();
  });

  it("supports inline blocker replies, worktree badges, and formatted Orchestrator logs in ConductorStage", async () => {
    const godMode = createGodModeFake({
      waiting: [
        {
          id: "input-t1-inline",
          task_id: "t1",
          project_id: "p1",
          kind: "decision_required",
          reason: "Agent asked for approval.",
          question: "\x1b[33mAuthorize the local commit?\x1b[0m",
          answer: null,
          created_at_unix: 10,
          answered_at_unix: null,
        },
      ],
    });
    const system = createInMemorySystem(godMode);
    system.listSessions = vi.fn().mockResolvedValue([
      {
        id: "sess-orch-1",
        project_id: "p1",
        task_id: "t1",
        provider_id: "codex-cli",
        provider_name: "Codex CLI",
        provider_kind: "codex_cli",
        model: "gpt-6.2-sol",
        effort: "medium",
        mode: "orchestrator",
        status: "completed",
        allowed_mcps: [],
        estimated_mcp_tokens_saved: 50000,
        rtk_enabled: false,
        log_path: "~/.kleiber/logs/sess-orch-1.jsonl",
        tmux_session: null,
        command_preview: "codex exec",
        started_at_unix: 100,
        finished_at_unix: 120,
        exit_code: 0,
        output_summary: "Finished turn",
        worktree_path: "/tmp/worktrees/p1/t1-fix",
      },
    ]);
    system.readSessionLogs = vi.fn().mockResolvedValue([
      {
        timestamp_unix: 101,
        stream: "agent",
        message: JSON.stringify({
          type: "item.completed",
          item: {
            type: "command_execution",
            command: "sh .gate",
            aggregated_output: "=== GATE GREEN ===",
            exit_code: 0,
          },
        }),
      },
      {
        timestamp_unix: 102,
        stream: "agent",
        message: JSON.stringify({
          type: "item.completed",
          item: {
            type: "agent_message",
            text: "All fixes are staged on the isolated branch.",
          },
        }),
      },
      {
        timestamp_unix: 103,
        stream: "agent",
        message: JSON.stringify({
          type: "turn.completed",
          usage: {
            input_tokens: 100_000,
            cached_input_tokens: 90_000,
            output_tokens: 2_000,
          },
        }),
      },
    ]);

    const user = userEvent.setup();
    render(<App system={system} />);
    await openTerminalTab(user);

    // Worktree badge and formatted Orchestrator log + token usage pill appear on t1.
    expect(await screen.findByTestId("worktree-badge")).toHaveTextContent(
      "worktree · kleiber/t1-fix",
    );
    expect(
      await screen.findByText("All fixes are staged on the isolated branch."),
    ).toBeInTheDocument();
    expect(screen.getByText(/100k in · 90% cached · 2k out/)).toBeInTheDocument();
    expect(screen.getByText(/Ran sh \.gate/)).toBeInTheDocument();

    // Toggle to Raw JSON and back to Formatted.
    await user.click(screen.getByRole("button", { name: "Raw JSON" }));
    expect(
      screen.getAllByText(/"item.completed"/).length,
    ).toBeGreaterThanOrEqual(2);
    await user.click(screen.getByRole("button", { name: "Formatted" }));

    // Reply directly inside the ConductorStage blocker banner.
    await user.type(
      screen.getByRole("textbox", { name: "Reply to blocker" }),
      "Go ahead and commit",
    );
    await user.click(screen.getByRole("button", { name: "Answer & Re-queue" }));
    expect(system.answerInputRequest).toHaveBeenCalledWith(
      "input-t1-inline",
      "Go ahead and commit",
    );
  });

  it("triages God Mode with live log drawer, waiting filters, collapsible errors, and bulk actions", async () => {
    const godMode = createGodModeFake({
      snapshot: {
        status: "running",
        enabled: true,
        max_concurrent: 4,
        in_flight: [
          {
            task_id: "t2",
            project_id: "p1",
            task_title: "Sync workouts",
            provider_id: "claude-personal",
            provider_name: "Claude Code",
            model: "sonnet",
            started_at_unix: Math.floor(Date.now() / 1000) - 95,
            session_id: "sess-run-2",
            cancelled: false,
          },
        ],
        idle_reason: null,
      },
      running: [
        {
          task: {
            task_id: "t2",
            project_id: "p1",
            task_title: "Sync workouts",
            provider_id: "claude-personal",
            provider_name: "Claude Code",
            model: "sonnet",
            started_at_unix: Math.floor(Date.now() / 1000) - 95,
            session_id: "sess-run-2",
            cancelled: false,
          },
          log_path: "~/.kleiber/logs/sess-run-2.jsonl",
          last_activity: "Ran cargo test",
        },
      ],
      manual_sessions: [
        {
          session_id: "sess-idle-1",
          task_id: "t1",
          task_title: "Fix audio session memory leak",
          project_id: "p1",
          provider_name: "Claude Code",
          model: "sonnet",
          tmux_session: "kleiber-t1",
          activity: "idle_at_prompt",
          occupies_slot: false,
          summary: "Done.",
          started_at_unix: 100,
        },
      ],
      waiting: [
        {
          id: "input-gate-1",
          task_id: "t1",
          project_id: "p1",
          kind: "retry_cap_reached",
          reason: "Gate failed",
          question: "\x1b[41mLine 1\x1b[0m\nLine 2\nLine 3\nLine 4\nLine 5",
          answer: null,
          created_at_unix: 1,
          answered_at_unix: null,
        },
        {
          id: "input-quota-1",
          task_id: "t2",
          project_id: "p1",
          kind: "providers_exhausted",
          reason: "Out of quota",
          question: "Re-queue when quota returns",
          answer: null,
          created_at_unix: 2,
          answered_at_unix: null,
        },
      ],
    });
    const system = createInMemorySystem(godMode);
    system.readSessionLogs = vi.fn().mockResolvedValue([
      {
        timestamp_unix: 10,
        stream: "agent",
        message: JSON.stringify({
          type: "item.completed",
          item: { type: "agent_message", text: "Checking build logs..." },
        }),
      },
    ]);

    const user = userEvent.setup();
    render(<App system={system} />);

    await user.click(await screen.findByTestId("god-mode-indicator"));
    const runningSection = await screen.findByRole("region", {
      name: "Running God Mode tasks",
    });
    expect(runningSection).toHaveTextContent("Ran cargo test");

    // Open inline live log drawer and refresh it.
    await user.click(within(runningSection).getByRole("button", { name: "Live log" }));
    const drawer = await screen.findByRole("region", { name: "Live session log" });
    expect(drawer).toHaveTextContent("Checking build logs...");
    await user.click(within(drawer).getByRole("button", { name: "Refresh" }));
    await user.click(within(drawer).getByRole("button", { name: "Close" }));

    // Waiting section shows real task title, collapsible ANSI-free error, filters, and bulk requeue.
    const waitingSection = screen.getByRole("region", {
      name: "Tasks waiting for input",
    });
    expect(waitingSection).toHaveTextContent("Fix audio session memory leak");
    expect(waitingSection).not.toHaveTextContent("Line 5");
    await user.click(within(waitingSection).getByRole("button", { name: "Expand error" }));
    expect(waitingSection).toHaveTextContent("Line 5");
    await user.click(within(waitingSection).getByRole("button", { name: "Show less" }));

    await user.click(within(waitingSection).getByRole("button", { name: "Quota" }));
    expect(waitingSection).not.toHaveTextContent("Line 1");
    expect(waitingSection).toHaveTextContent("Re-queue when quota returns");

    await user.click(
      within(waitingSection).getByRole("button", {
        name: "Re-queue all exhausted (1)",
      }),
    );
    expect(system.answerInputRequest).toHaveBeenCalledWith(
      "input-quota-1",
      "Quota restored; re-queued for God Mode.",
    );

    // Bulk suspend all idle manual sessions.
    await user.click(
      screen.getByRole("button", { name: "Suspend all idle (1)" }),
    );
    expect(system.suspendGodModeSession).toHaveBeenCalledWith("sess-idle-1");
  });
});

describe("Global keyboard shortcuts", () => {
  function press(
    init: KeyboardEventInit,
    target: Element = document.body,
  ): boolean {
    let notCancelled = true;
    act(() => {
      notCancelled = fireEvent.keyDown(target, { metaKey: true, ...init });
    });
    return !notCancelled;
  }
  const digit = (n: number) => ({ key: String(n), code: `Digit${n}` });
  const bracket = (step: -1 | 1) => ({
    key: step === 1 ? "}" : "{",
    code: step === 1 ? "BracketRight" : "BracketLeft",
    shiftKey: true,
  });
  const dialog = (name: string) => screen.queryByRole("dialog", { name });
  const heading = (name: string) =>
    screen.queryByRole("heading", { level: 1, name });

  const task = (id: string, projectId: string, title: string): Task => ({
    id,
    project_id: projectId,
    external_code: id,
    title,
    description: "",
    status: "todo",
    priority: "medium",
    complexity: "standard",
    verification_command: null,
    depends_on: [],
    blocked_by: null,
  });
  const liveSession = (n: number): SessionRecord => ({
    id: `sess-${n}`,
    project_id: "p1",
    task_id: `t${n}`,
    provider_id: "claude-personal",
    provider_name: "Claude Code (Claude Pro)",
    provider_kind: "claude_cli",
    model: "opus",
    effort: "high",
    mode: "conductor",
    status: "running",
    allowed_mcps: [],
    estimated_mcp_tokens_saved: 0,
    rtk_enabled: true,
    log_path: `~/.kleiber/logs/sess-${n}.jsonl`,
    tmux_session: `kleiber-sess-${n}`,
    command_preview: "claude",
    started_at_unix: 1000 + n,
    finished_at_unix: null,
    exit_code: null,
    output_summary: "Active in tmux",
  });

  async function renderWithTabs() {
    const system = createInMemorySystem();
    const exitHandlers: Array<(session: string) => void> = [];
    const tasks = [task("t1", "p1", "Alpha"), task("t2", "p1", "Beta")];
    const sessions = [liveSession(1), liveSession(2)];
    system.listTasks = vi.fn().mockImplementation(async () => [...tasks]);
    system.listSessions = vi.fn().mockImplementation(async () => [...sessions]);
    system.onPtyExit = vi.fn().mockImplementation(async (cb) => {
      exitHandlers.push(cb);
      return () => {};
    });
    const user = userEvent.setup();
    render(<App system={system} />);
    await openTerminalTab(user);
    await screen.findByRole("tablist", { name: "Live terminal sessions" });
    const activeTab = () =>
      within(
        screen.getByRole("tablist", { name: "Live terminal sessions" }),
      ).getByRole("tab", { selected: true }).textContent;
    const exit = async (n: number) => {
      sessions[n - 1]!.status = "completed";
      await act(async () => {
        exitHandlers.forEach((handler) => handler(`kleiber-sess-${n}`));
      });
    };
    return { system, activeTab, exit };
  }

  describe("manual task order", () => {
    const titles = () =>
      screen
        .getAllByRole("button", { name: /^(Alpha|Beta|Gamma)/ })
        .map((b) => b.textContent!.match(/Alpha|Beta|Gamma/)![0]);

    async function renderThree() {
      const user = userEvent.setup();
      const system = createInMemorySystem();
      const saved = [
        task("t1", "p1", "Alpha"),
        task("t2", "p1", "Beta"),
        task("t3", "p1", "Gamma"),
      ];
      system.listTasks = vi.fn().mockImplementation(async () => [...saved]);
      render(<App system={system} />);
      await openReadyQueue(user);
      await screen.findByRole("button", { name: /^Alpha/ });
      return system;
    }

    it("reorders at once with Alt+ArrowDown and saves the new position", async () => {
      const system = await renderThree();
      expect(titles()).toEqual(["Alpha", "Beta", "Gamma"]);

      fireEvent.keyDown(screen.getByRole("button", { name: /^Alpha/ }), {
        key: "ArrowDown",
        altKey: true,
      });

      expect(titles()).toEqual(["Beta", "Alpha", "Gamma"]);
      expect(system.reorderTasks).toHaveBeenCalledWith("t1", 1);
    });

    it("rolls back to the saved order and shows the error when saving fails", async () => {
      const system = await renderThree();
      system.reorderTasks = vi.fn().mockRejectedValue("database is locked");

      fireEvent.keyDown(screen.getByRole("button", { name: /^Gamma/ }), {
        key: "ArrowUp",
        altKey: true,
      });

      expect(await screen.findByText(/database is locked/)).toBeInTheDocument();
      await waitFor(() =>
        expect(titles()).toEqual(["Alpha", "Beta", "Gamma"]),
      );
    });

    it("still shows the original order when reloading after a failure also fails", async () => {
      const system = await renderThree();
      system.reorderTasks = vi.fn().mockRejectedValue("database is locked");
      system.listTasks = vi.fn().mockRejectedValue("offline");

      fireEvent.keyDown(screen.getByRole("button", { name: /^Gamma/ }), {
        key: "ArrowUp",
        altKey: true,
      });

      expect(await screen.findByText(/offline/)).toBeInTheDocument();
    });
  });

  it("switches project from the command palette", async () => {
    const user = userEvent.setup();
    render(<App system={createInMemorySystem()} />);
    await screen.findByRole("textbox", { name: "Message Project Lead" });

    press({ key: "k" });
    await user.type(screen.getByLabelText("Command Palette search"), "UOC");
    await user.click(screen.getByRole("button", { name: /UOC Studies/ }));
    expect(heading("UOC Studies")).toBeInTheDocument();
  });

  it("selects and cycles the live tabs of the active project", async () => {
    const { activeTab } = await renderWithTabs();
    expect(activeTab()).toContain("Alpha");

    press(digit(2));
    expect(activeTab()).toContain("Beta");
    press(digit(7));
    expect(activeTab()).toContain("Beta");

    press(bracket(1));
    expect(activeTab()).toContain("Alpha");
    press(bracket(-1));
    expect(activeTab()).toContain("Beta");
    press(digit(1));
    expect(activeTab()).toContain("Alpha");
  });

  it("brings the terminal into view with Cmd+2 from the Tasks tab", async () => {
    const { activeTab } = await renderWithTabs();
    const user = userEvent.setup();
    await user.click(screen.getByRole("tab", { name: /^Tasks/ }));
    press(digit(2));
    expect(await screen.findByRole("tab", { name: "Terminal" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(activeTab()).toContain("Beta");
  });

  it("opens the exact session chosen in the palette and returns to the latest", async () => {
    const system = createInMemorySystem();
    system.listTasks = vi.fn().mockResolvedValue([task("t1", "p1", "Alpha")]);
    const past = (id: string, startedAt: number): SessionRecord => ({
      ...liveSession(1),
      id,
      status: "completed",
      tmux_session: null,
      started_at_unix: startedAt,
      output_summary: `Summary of ${id}`,
    });
    system.listSessions = vi
      .fn()
      .mockResolvedValue([past("older", 100), past("newer", 200)]);
    const user = userEvent.setup();
    render(<App system={system} />);
    await screen.findByRole("button", { name: /^Alpha/ });

    press({ key: "k" });
    await user.type(
      within(dialog("Command Palette")!).getByRole("textbox"),
      "Summary of older",
    );
    await user.click(await screen.findByText("Summary of older"));

    expect(await screen.findByText(/\] Summary of older/)).toBeInTheDocument();
    expect(system.readSessionLogs).toHaveBeenLastCalledWith("older", 100);
    expect(
      screen.queryByRole("button", { name: "Run .gate" }),
    ).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Back to latest" }));
    expect(await screen.findByText(/\] Summary of newer/)).toBeInTheDocument();
    expect(system.readSessionLogs).toHaveBeenLastCalledWith("newer", 100);

    // The preview is available after a first session too.
    await user.click(screen.getByRole("button", { name: "Command preview" }));
    expect(
      screen.getByText(/\$ claude --model opus --strict-mcp-config/),
    ).toBeInTheDocument();
  });

  it("never offers another project's memory for editing when reading fails", async () => {
    const system = createInMemorySystem();
    const read = system.readMemory;
    system.readMemory = vi.fn().mockImplementation(async (id: string) => {
      if (id === "p1") return { ...(await read(id)), content: "Memory of p1" };
      throw new Error("unreadable");
    });
    const user = userEvent.setup();
    render(<App system={system} />);
    const tools = () => screen.findByRole("button", { name: "Workspace tools" });
    await user.click(await tools());
    expect(await screen.findByDisplayValue("Memory of p1")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Close" }));
    await user.click(screen.getByRole("button", { name: /parked workspaces/ }));
    await user.click(await screen.findByRole("button", { name: /^UOC Studies/ }));
    await user.click(await tools());
    expect(await screen.findByText(/unreadable/)).toBeInTheDocument();
    expect(screen.queryByDisplayValue("Memory of p1")).not.toBeInTheDocument();
  });

  it("shows the project that received a new task", async () => {
    const system = createInMemorySystem();
    const user = userEvent.setup();
    render(<App system={system} />);
    await screen.findByRole("textbox", { name: "Message Project Lead" });
    await user.click(screen.getByRole("button", { name: "+ Task" }));
    await user.click(screen.getByRole("button", { name: "Manual" }));
    await user.selectOptions(screen.getByLabelText("Task project"), "p2");
    await user.type(screen.getByPlaceholderText("Task title..."), "Read unit 3");
    await user.click(screen.getByRole("button", { name: "Create task" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "UOC Studies" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("button", { name: /^Read unit 3/ }),
    ).toBeInTheDocument();
  });

  it("re-queues batch tasks paused by quota from the Inbox", async () => {
    const system = createInMemorySystem();
    system.listTasks = vi.fn().mockResolvedValue([
      {
        ...task("t1", "p1", "Alpha"),
        status: "awaiting_decision",
        blocked_by: "Autonomous batch stopped: rate limit hit",
      },
    ]);
    const user = userEvent.setup();
    render(<App system={system} />);
    await user.click(await screen.findByRole("button", { name: /Inbox/ }));
    await user.click(
      await screen.findByRole("button", { name: "Re-queue all exhausted (1)" }),
    );
    expect(system.unblockTask).toHaveBeenCalledWith("t1");
  });

  it("explains why a launch could not be prepared and retries", async () => {
    const system = createInMemorySystem();
    system.listTasks = vi.fn().mockResolvedValue([task("t1", "p1", "Alpha")]);
    const plan = vi.mocked(system.prepareTaskLaunch).getMockImplementation()!;
    let broken = true;
    vi.mocked(system.prepareTaskLaunch).mockImplementation(async (input) => {
      if (broken) throw new Error("no provider has quota left");
      return plan(input);
    });
    const user = userEvent.setup();
    render(<App system={system} />);
    await openTerminalTab(user);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Could not prepare a launch: no provider has quota left",
    );
    expect(screen.queryByText(/Preparing Fresh/)).not.toBeInTheDocument();
    expect(screen.queryByText(/38k tok/)).not.toBeInTheDocument();

    broken = false;
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText(/0 MCP \(-48k tok\)/)).toBeInTheDocument();
    expect(
      screen.queryByText(/Could not prepare a launch/),
    ).not.toBeInTheDocument();
  });

  it("chooses the launch mode and reorders tasks inside a project", async () => {
    const system = createInMemorySystem();
    system.listTasks = vi
      .fn()
      .mockResolvedValue([task("t1", "p1", "Alpha"), task("t2", "p1", "Beta")]);
    const user = userEvent.setup();
    render(<App system={system} />);

    await user.click(
      await screen.findByRole("button", { name: "Move Alpha down" }),
    );
    expect(system.reorderTasks).toHaveBeenLastCalledWith("t1", 1);
    fireEvent.keyDown(screen.getByRole("button", { name: /^Alpha/ }), {
      key: "ArrowUp",
      altKey: true,
    });
    expect(system.reorderTasks).toHaveBeenLastCalledWith("t1", 0);

    await openTerminalTab(user);
    await user.click(screen.getByRole("button", { name: "Orchestrator" }));
    await waitFor(() =>
      expect(system.prepareTaskLaunch).toHaveBeenLastCalledWith(
        expect.objectContaining({ mode: "orchestrator" }),
      ),
    );
  });

  it("never closes a running session with Cmd+W, and dismisses an exited tab", async () => {
    const { system, exit } = await renderWithTabs();
    const sessionTabs = () =>
      within(
        screen.getByRole("tablist", { name: "Live terminal sessions" }),
      ).getAllByRole("tab");

    expect(press({ key: "w" })).toBe(true);
    expect(
      await screen.findByText(/Session is still running/),
    ).toBeInTheDocument();
    expect(system.moveTask).not.toHaveBeenCalled();
    expect(sessionTabs()).toHaveLength(2);

    await exit(1);
    expect(sessionTabs()).toHaveLength(2);
    press({ key: "w" });
    expect(sessionTabs()).toHaveLength(1);
  });

  it("starts the selected idle task with Cmd+T and otherwise opens the new task dialog", async () => {
    const system = createInMemorySystem();
    system.listTasks = vi
      .fn()
      .mockResolvedValue([task("t1", "p1", "Alpha")]);
    render(<App system={system} />);
    await screen.findByRole("button", { name: /Alpha/ });

    press({ key: "t", repeat: true });
    expect(system.launchTaskSession).not.toHaveBeenCalled();

    press({ key: "t" });
    await waitFor(() => {
      expect(system.launchTaskSession).toHaveBeenCalledTimes(1);
    });
    await screen.findByTestId("embedded-pty-terminal");

    press({ key: "t" });
    expect(screen.getByLabelText("Semantic task prompt")).toBeInTheDocument();
    expect(system.launchTaskSession).toHaveBeenCalledTimes(1);

    // Navigation is inert behind a dialog; Cmd+W closes the dialog.
    press({ key: "b" });
    expect(
      screen.getByRole("button", { name: /Settings & Subscriptions/ }),
    ).toBeInTheDocument();
    press({ key: "w" });
    expect(
      screen.queryByLabelText("Semantic task prompt"),
    ).not.toBeInTheDocument();
  });

  it("toggles the sidebar with Cmd+B", async () => {
    render(<App system={createInMemorySystem()} />);
    await screen.findByRole("textbox", { name: "Message Project Lead" });
    const settingsButton = () =>
      screen.queryByRole("button", { name: /Settings & Subscriptions/ });

    press({ key: "b" });
    expect(settingsButton()).not.toBeInTheDocument();
    press({ key: "b" });
    expect(settingsButton()).toBeInTheDocument();
  });

  it("opens Settings, the palette and the shortcut reference, one dialog closing at a time", async () => {
    const user = userEvent.setup();
    render(<App system={createInMemorySystem()} />);
    await screen.findByRole("textbox", { name: "Message Project Lead" });

    press({ key: "," });
    expect(await screen.findByRole("dialog", { name: "Settings" })).toBeVisible();
    press({ key: "," });
    expect(dialog("Settings")).not.toBeInTheDocument();

    press({ key: "/" });
    expect(dialog("Keyboard Shortcuts")).toHaveTextContent("⌘1 – ⌘9");
    await user.keyboard("{Escape}");
    expect(dialog("Keyboard Shortcuts")).not.toBeInTheDocument();

    press({ key: "?", shiftKey: true });
    await user.click(screen.getByRole("button", { name: "Esc" }));
    expect(dialog("Keyboard Shortcuts")).not.toBeInTheDocument();

    press({ key: "k" });
    press({ key: "/" });
    expect(dialog("Command Palette")).not.toBeInTheDocument();
    press({ key: "w" });
    expect(dialog("Keyboard Shortcuts")).not.toBeInTheDocument();

    press({ key: "k" });
    await user.click(
      screen.getByRole("button", { name: /Keyboard Shortcuts/ }),
    );
    expect(dialog("Keyboard Shortcuts")).toBeInTheDocument();
    press({ key: "/" });
    press({ key: "k" });
    await user.type(
      screen.getByLabelText("Command Palette search"),
      "sidebar",
    );
    await user.click(screen.getByRole("button", { name: /Toggle Sidebar/ }));
    expect(
      screen.queryByRole("button", { name: /Settings & Subscriptions/ }),
    ).not.toBeInTheDocument();

    press({ key: "k" });
    press({ key: "w" });
    expect(dialog("Command Palette")).not.toBeInTheDocument();
  });

  it("intercepts Command chords before a focused terminal and leaves Control chords to it", async () => {
    render(<App system={createInMemorySystem()} />);
    await screen.findByRole("textbox", { name: "Message Project Lead" });

    // Behaves like xterm's textarea, which consumes the keys it sees.
    const terminal = document.createElement("textarea");
    const received = vi.fn((event: Event) => event.stopPropagation());
    terminal.addEventListener("keydown", received);
    document.body.appendChild(terminal);
    terminal.focus();

    expect(press({ key: "b" }, terminal)).toBe(true);
    expect(
      screen.queryByRole("button", { name: /Settings & Subscriptions/ }),
    ).not.toBeInTheDocument();
    expect(received).not.toHaveBeenCalled();

    for (const key of ["k", "w", "b", "t"]) {
      expect(press({ key, metaKey: false, ctrlKey: true }, terminal)).toBe(
        false,
      );
    }
    expect(received).toHaveBeenCalledTimes(4);
    expect(dialog("Command Palette")).not.toBeInTheDocument();

    for (const key of ["q", "h", "m", "c", "v"]) {
      expect(press({ key }, terminal)).toBe(false);
    }

    // A dialog takes focus away so typing no longer reaches the PTY.
    press({ key: "/" }, terminal);
    expect(terminal).not.toHaveFocus();
    terminal.remove();
  });
});

describe("Collapsible and resizable layout", () => {
  const collapsedAgents = { ...DEFAULT_LAYOUT, agentsColumn: { collapsed: true, width: 320 } };

  it("collapses and expands each left panel independently and persists it", async () => {
    const user = userEvent.setup();
    const system = createInMemorySystem();
    render(<App system={system} />);
    await openReadyQueue(user);
    await screen.findByRole("button", { name: "Collapse agents column" });

    await user.click(
      screen.getByRole("button", { name: "Collapse projects sidebar" }),
    );
    expect(
      screen.getByRole("button", { name: "Expand projects sidebar" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Collapse agents column" }),
    ).toBeInTheDocument();
    expect(system.saveLayout).toHaveBeenLastCalledWith(
      expect.objectContaining({
        projectsSidebar: expect.objectContaining({ collapsed: true }),
        agentsColumn: expect.objectContaining({ collapsed: false }),
      }),
    );
    expect(document.querySelector(".kleiber-shell")).toHaveStyle({
      gridTemplateColumns: "56px 320px 1fr",
    });

    await user.click(
      screen.getByRole("button", { name: "Collapse agents column" }),
    );
    expect(
      screen.getByRole("button", { name: "Expand agents column" }),
    ).toBeInTheDocument();
    expect(screen.queryAllByRole("separator")).toHaveLength(0);

    await user.click(
      screen.getByRole("button", { name: "Expand projects sidebar" }),
    );
    await user.click(
      screen.getByRole("button", { name: "Expand agents column" }),
    );
    expect(document.querySelector(".kleiber-shell")).toHaveStyle({
      gridTemplateColumns: "248px 320px 1fr",
    });
  });

  it("restores a persisted collapsed state and switches project from the rail", async () => {
    const user = userEvent.setup();
    const system = createInMemorySystem();
    (system.getLayout as ReturnType<typeof vi.fn>).mockResolvedValue({
      projectsSidebar: { collapsed: true, width: 300 },
      agentsColumn: collapsedAgents.agentsColumn,
    });
    render(<App system={system} />);
    await screen.findByRole("button", { name: "Expand projects sidebar" });
    await user.click(
      await screen.findByRole("button", { name: /^Kona Coach$/ }),
    );
    expect(
      screen.getByRole("button", { name: /^Kona Coach$/ }),
    ).toHaveAttribute("aria-current", "true");
    await user.keyboard("{Meta>}k{/Meta}");
    await user.type(
      await screen.findByLabelText("Command Palette search"),
      "Ready Queue",
    );
    await user.click(screen.getByRole("button", { name: /Go to Ready Queue/ }));
    expect(
      await screen.findByRole("button", { name: "Expand agents column" }),
    ).toBeInTheDocument();
  });

  it("resizes both columns by dragging, saving once per drag, and resets on double click", async () => {
    const user = userEvent.setup();
    const system = createInMemorySystem();
    render(<App system={system} />);
    await openReadyQueue(user);
    await screen.findByRole("separator", { name: "Resize agents column" });
    const sidebar = screen.getByRole("separator", {
      name: "Resize projects sidebar",
    });
    const agents = screen.getByRole("separator", {
      name: "Resize agents column",
    });
    expect(sidebar).toHaveAttribute("aria-valuenow", "248");

    fireEvent.mouseDown(sidebar, { clientX: 248, button: 0 });
    fireEvent.mouseMove(window, { clientX: 300 });
    fireEvent.mouseMove(window, { clientX: 340 });
    expect(system.saveLayout).not.toHaveBeenCalled();
    expect(document.querySelector(".kleiber-shell")).toHaveStyle({
      gridTemplateColumns: "340px 320px 1fr",
    });
    fireEvent.mouseUp(window);
    expect(system.saveLayout).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(agents, { key: "End" });
    expect(agents).toHaveAttribute("aria-valuenow", "560");
    fireEvent.doubleClick(agents);
    expect(agents).toHaveAttribute("aria-valuenow", "320");
    fireEvent.doubleClick(sidebar);
    expect(sidebar).toHaveAttribute("aria-valuenow", "248");
  });

  it("offers layout actions in the command palette", async () => {
    const user = userEvent.setup();
    const system = createInMemorySystem();
    render(<App system={system} />);
    await openReadyQueue(user);
    await screen.findByRole("button", { name: "Collapse agents column" });

    async function runPaletteAction(query: string, name: RegExp) {
      await user.keyboard("{Meta>}k{/Meta}");
      await user.type(screen.getByLabelText("Command Palette search"), query);
      await user.click(screen.getByRole("button", { name }));
    }

    await runPaletteAction("projects sidebar", /Collapse \/ Expand Projects/);
    expect(
      screen.getByRole("button", { name: "Expand projects sidebar" }),
    ).toBeInTheDocument();
    await runPaletteAction("agents column", /Collapse \/ Expand Agents/);
    expect(
      screen.getByRole("button", { name: "Expand agents column" }),
    ).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Expand projects sidebar" }),
    );
    fireEvent.keyDown(
      screen.getByRole("separator", { name: "Resize projects sidebar" }),
      { key: "End" },
    );
    await runPaletteAction("reset column", /Reset Column Widths/);
    expect(
      screen.getByRole("separator", { name: "Resize projects sidebar" }),
    ).toHaveAttribute("aria-valuenow", "248");
  });
});
