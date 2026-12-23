import { describe, expect, it, vi } from "vitest";
import { TauriSystemAdapter } from "./tauriAdapter";
import { DEFAULT_APPEARANCE } from "../domain/appearance";
import { DEFAULT_LAYOUT } from "../domain/layout";
import type { HealthSummary, ModelRecommendation } from "../domain/health";

describe("TauriSystemAdapter", () => {
  it("invokes get_health and recommend_routing over IPC", async () => {
    const health: HealthSummary = {
      app_name: "Kleiber",
      version: "0.1.0",
      configured_providers: [],
      open_source_mode: true,
    };
    const recommendation: ModelRecommendation = {
      provider_id: "antigravity",
      provider_name: "Antigravity (Google AI Pro)",
      provider_kind: "agy_cli",
      model: "gemini-4-hydrogen-low",
      effort: "low",
      reason: "Light task",
    };
    const call = vi
      .fn()
      .mockResolvedValueOnce(health)
      .mockResolvedValueOnce(recommendation);
    const adapter = new TauriSystemAdapter(call);

    expect(await adapter.getHealth()).toEqual(health);
    expect(await adapter.recommendRouting("light")).toEqual(recommendation);
  });

  it("registers and removes MCP servers over IPC", async () => {
    const call = vi.fn().mockResolvedValue([]);
    const adapter = new TauriSystemAdapter(call);
    const server = {
      name: "tracker",
      capabilities: [],
      estimated_schema_tokens: 0,
    };
    await adapter.registerMcpServer(server);
    await adapter.removeMcpServer("tracker");
    expect(call.mock.calls).toEqual([
      ["cmd_register_mcp_server", { server }],
      ["cmd_remove_mcp_server", { name: "tracker" }],
    ]);
  });

  it("previews conventions and refreshes only the selected projects over IPC", async () => {
    const call = vi.fn().mockResolvedValue([]);
    const adapter = new TauriSystemAdapter(call);
    expect(await adapter.previewConventions()).toEqual([]);
    expect(await adapter.refreshConventions(["p1", "p2"])).toEqual([]);
    expect(call.mock.calls).toEqual([
      ["cmd_preview_conventions"],
      ["cmd_refresh_conventions", { projectIds: ["p1", "p2"] }],
    ]);
  });

  it("invokes all portfolio, Kanban, and memory IPC commands", async () => {
    const call = vi.fn().mockResolvedValue({});
    const unlisten = vi.fn();
    const subscribe = vi.fn().mockImplementation(async (_event, cb) => {
      cb({ session: "kleiber-s1", data: "hi", reason: "Approval required" });
      return unlisten;
    });
    const adapter = new TauriSystemAdapter(call, subscribe);

    await adapter.listProjects();
    await adapter.registerProject({
      id: "p1",
      name: "Demo",
      relative_path: "~/Projects/demo",
      kind: "git_repository",
      phase: "prioritized",
    });
    await adapter.onboardWorkspace({
      mode: "git_clone",
      name: "Backoffice",
      target_path: "~/Projects/backoffice",
      repository_url: "https://github.com/org/Backoffice",
      init_git: false,
      phase: "active",
      bootstrap_memory: true,
    });
    await adapter.pickWorkspaceDirectory();
    const onProgress = vi.fn();
    await adapter.onOnboardingProgress(onProgress);
    expect(onProgress).toHaveBeenCalled();
    await adapter.changeProjectPhase("p1", "queue");
    await adapter.listTasks({
      project_id: null,
      status: null,
      priority: null,
      prioritized_only: false,
    });
    await adapter.createTask({
      id: "t1",
      project_id: "p1",
      external_code: null,
      title: "Test",
      description: "",
      status: "todo",
      priority: "high",
      complexity: "light",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    });
    await adapter.triageTaskTurn({
      project_id: "p1",
      existing_task_id: null,
      user_prompt: "Prepare signed DMG release",
      history: [],
      provider_override: null,
    });
    await adapter.moveTask("t1", "in_progress");
    await adapter.reorderTasks("t1", 2);
    await adapter.blockTask("t1", "Decision");
    await adapter.unblockTask("t1");
    await adapter.importTasks("p1", "~/f.json", "features_json");
    await adapter.readMemory("p1");
    await adapter.bootstrapMemory("p1", true);
    await adapter.saveMemory("p1", "# MEMORY");
    await adapter.exportKanban("p1");
    await adapter.prepareTaskLaunch({
      task_id: "t1",
      mode: "conductor",
      required_capabilities: [],
      provider_override: null,
    });
    await adapter.launchTaskSession({
      task_id: "t1",
      mode: "orchestrator",
      required_capabilities: [],
      provider_override: null,
    });
    await adapter.listSessions("p1");
    await adapter.readSessionLogs("sess-1", 50);
    await adapter.tmuxCapturePane("kleiber-s1");
    await adapter.tmuxSendKeys("kleiber-s1", "status");
    await adapter.tmuxSendLiteral("kleiber-s1", "code#123");
    await adapter.tmuxSendSpecialKey("kleiber-s1", "Down");
    await adapter.tmuxOpenInTerminal("kleiber-s1");
    await adapter.openExternalUrl("https://github.com/jarcos/kleiber");
    await adapter.writeClipboardText("copied from terminal");
    await adapter.checkUpdate();
    await adapter.installUpdate();
    await adapter.ptyAttach("kleiber-s1", 100, 30);
    await adapter.ptyWrite("kleiber-s1", "ls\n");
    await adapter.ptyResize("kleiber-s1", 120, 36);
    await adapter.ptyDetach("kleiber-s1");
    const onData = vi.fn();
    const onExit = vi.fn();
    const onNeedsInput = vi.fn();
    await adapter.onPtyData(onData);
    await adapter.onPtyExit(onExit);
    await adapter.onPtyNeedsInput(onNeedsInput);
    expect(onData).toHaveBeenCalledWith("kleiber-s1", "hi");
    expect(onExit).toHaveBeenCalledWith("kleiber-s1");
    expect(onNeedsInput).toHaveBeenCalledWith(
      "kleiber-s1",
      "Approval required",
    );
    await adapter.getAppearance();
    await adapter.saveAppearance(DEFAULT_APPEARANCE);
    await adapter.getLayout();
    await adapter.saveLayout(DEFAULT_LAYOUT);
    await adapter.listSystemFonts();
    await adapter.getSettings();
    await adapter.saveSettings({
      dataDir: "~/.kleiber",
      theme: "system",
      preferredTerminal: "iterm",
      maxPrioritizedProjects: 3,
      providers: [],
      providerRuntime: [],
      mcpCatalog: [],
      useRtk: false,
      ntfyTopic: null,
      ntfyServer: "https://ntfy.sh",
      terminalPermissionMode: "ask",
    });
    await adapter.checkProvidersReadiness();
    await adapter.ptyAttachSignin("claude-personal", 90, 20);
    await adapter.listQuotas();
    await adapter.syncLiveQuotas();
    await adapter.setProviderQuota("antigravity", 100);
    await adapter.failoverSession("sess-1");
    await adapter.verifySessionGate("sess-1");
    await adapter.runAutonomousBatch({ project_id: "p1", max_tasks: 2 });
    await adapter.getTelemetryOverview();
    await adapter.evaluateProposals();
    await adapter.decideProposal("prop-1", true);
    await adapter.syncProjectSkills("p1");
    await adapter.migrateProjectHandoffs("p1");

    expect(call.mock.calls.map((c) => c[0])).toEqual([
      "cmd_list_projects",
      "cmd_register_project",
      "cmd_onboard_workspace",
      "cmd_pick_workspace_directory",
      "cmd_change_project_phase",
      "cmd_list_tasks",
      "cmd_create_task",
      "cmd_triage_task_turn",
      "cmd_move_task",
      "cmd_reorder_tasks",
      "cmd_block_task",
      "cmd_unblock_task",
      "cmd_import_tasks",
      "cmd_read_memory",
      "cmd_bootstrap_memory",
      "cmd_save_memory",
      "cmd_export_kanban",
      "cmd_prepare_task_launch",
      "cmd_launch_task_session",
      "cmd_list_sessions",
      "cmd_read_session_logs",
      "cmd_tmux_capture_pane",
      "cmd_tmux_send_keys",
      "cmd_tmux_send_literal",
      "cmd_tmux_send_special_key",
      "cmd_tmux_open_in_terminal",
      "cmd_open_external_url",
      "cmd_write_clipboard_text",
      "cmd_check_update",
      "cmd_install_update",
      "cmd_pty_attach",
      "cmd_pty_write",
      "cmd_pty_resize",
      "cmd_pty_detach",
      "cmd_get_appearance",
      "cmd_save_appearance",
      "cmd_get_layout",
      "cmd_save_layout",
      "cmd_list_system_fonts",
      "cmd_get_settings",
      "cmd_save_settings",
      "cmd_check_providers_readiness",
      "cmd_pty_attach_signin",
      "cmd_list_quotas",
      "cmd_sync_live_quotas",
      "cmd_set_provider_quota",
      "cmd_failover_session",
      "cmd_verify_session_gate",
      "cmd_run_autonomous_batch",
      "cmd_get_telemetry_overview",
      "cmd_evaluate_proposals",
      "cmd_decide_proposal",
      "cmd_sync_project_skills",
      "cmd_migrate_project_handoffs",
    ]);
  });

  it("translates native webview drag-drop events into file drop events", async () => {
    const stop = vi.fn();
    let emit: (payload: unknown) => void = () => {};
    const adapter = new TauriSystemAdapter(vi.fn(), vi.fn(), async (handler) => {
      emit = (payload) => handler({ payload } as never);
      return stop;
    });
    const handler = vi.fn();

    const unlisten = await adapter.onFileDrop(handler);
    const position = { x: 12, y: 34 };
    emit({ type: "enter", paths: ["/tmp/a"], position });
    emit({ type: "over", position });
    emit({ type: "drop", paths: ["/tmp/a", "/tmp/b"], position });
    emit({ type: "leave" });

    expect(handler.mock.calls.map((c) => c[0])).toEqual([
      { type: "over", x: 12, y: 34 },
      { type: "over", x: 12, y: 34 },
      { type: "drop", paths: ["/tmp/a", "/tmp/b"], x: 12, y: 34 },
      { type: "leave" },
    ]);
    expect(unlisten).toBe(stop);
  });


  it("invokes the God Mode commands and subscribes to status changes", async () => {
    const call = vi.fn().mockResolvedValue({});
    const unlisten = vi.fn();
    const snapshot = {
      status: "running",
      enabled: true,
      max_concurrent: 2,
      in_flight: [],
      idle_reason: null,
    };
    const subscribe = vi.fn().mockImplementation(async (_event, cb) => {
      cb(snapshot);
      return unlisten;
    });
    const adapter = new TauriSystemAdapter(call, subscribe);

    await adapter.getGodModeOverview();
    await adapter.setGodModeEnabled(true);
    await adapter.setGodModeLimit(3);
    await adapter.stopAllGodMode();
    await adapter.suspendGodModeSession("sess-1");
    await adapter.answerInputRequest("input-t1-1", "Use SQLite");
    await adapter.setProjectGodModeExcluded("p1", true);
    await adapter.readLeadThread("p1");
    await adapter.saveLeadThread("p1", "# Thread");
    await adapter.sendLeadMessage({ project_id: "p1", message: "Start now" });
    await adapter.failoverLead("p1", "antigravity");
    await adapter.reportSubagentToLead("p1", "t1", "s1", "Gate green");
    expect(call.mock.calls).toEqual([
      ["cmd_god_mode_overview"],
      ["cmd_set_god_mode_enabled", { enabled: true }],
      ["cmd_set_god_mode_limit", { limit: 3 }],
      ["cmd_god_mode_stop_all"],
      ["cmd_god_mode_suspend_session", { sessionId: "sess-1" }],
      ["cmd_answer_input_request", { requestId: "input-t1-1", answer: "Use SQLite" }],
      ["cmd_set_project_god_mode_excluded", { projectId: "p1", excluded: true }],
      ["cmd_read_lead_thread", { projectId: "p1" }],
      ["cmd_save_lead_thread", { projectId: "p1", markdown: "# Thread" }],
      ["cmd_send_lead_message", { request: { project_id: "p1", message: "Start now" } }],
      ["cmd_failover_lead", { projectId: "p1", targetProviderId: "antigravity" }],
      [
        "cmd_report_subagent_to_lead",
        { projectId: "p1", taskId: "t1", sessionId: "s1", message: "Gate green" },
      ],
    ]);

    const handler = vi.fn();
    const stop = await adapter.onGodModeChanged(handler);
    expect(subscribe).toHaveBeenCalledWith("god-mode-changed", expect.any(Function));
    expect(handler).toHaveBeenCalledWith(snapshot);
    stop();
    expect(unlisten).toHaveBeenCalled();
  });

  it("sends task images and attachment commands over IPC", async () => {
    const call = vi.fn().mockResolvedValue({});
    const adapter = new TauriSystemAdapter(call);
    const input = {
      id: "t1",
      project_id: "p1",
      external_code: null,
      title: "Fix",
      description: "",
      status: "todo" as const,
      priority: "medium" as const,
      complexity: "standard" as const,
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    };

    await adapter.createTask(input, ["/drop/a.png"]);
    await adapter.createTask(input);
    await adapter.previewImageSources(["/drop/a.png"]);
    await adapter.pickImageFiles();
    await adapter.taskAttachmentPreview("t1", "t1/01-a.png");
    await adapter.removeTaskAttachment("t1", "t1/01-a.png");
    await adapter.deleteTask("t1");

    expect(call.mock.calls).toEqual([
      ["cmd_create_task", { input, attachmentPaths: ["/drop/a.png"] }],
      ["cmd_create_task", { input, attachmentPaths: [] }],
      ["cmd_preview_image_sources", { paths: ["/drop/a.png"] }],
      ["cmd_pick_image_files"],
      [
        "cmd_task_attachment_preview",
        { taskId: "t1", storedPath: "t1/01-a.png" },
      ],
      [
        "cmd_remove_task_attachment",
        { taskId: "t1", storedPath: "t1/01-a.png" },
      ],
      ["cmd_delete_task", { taskId: "t1" }],
    ]);
  });
});
