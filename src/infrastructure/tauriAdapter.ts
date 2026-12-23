import type { ConventionsRefreshReport } from "../domain/conventions";
import type { LayoutSettings } from "../domain/layout";
import type { AppearanceSettings, FontFamily } from "../domain/appearance";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";
import type { SystemPort } from "../application/systemPort";
import type { ImageSourcePreview } from "../domain/attachments";
import type {
  HealthSummary,
  ModelRecommendation,
  ProviderProfile,
  TaskComplexity,
} from "../domain/health";
import type { FileDropEvent } from "../domain/terminalDrop";
import type {
  GodModeOverview,
  GodModeSnapshot,
  InputRequest,
  StopAllReport,
} from "../domain/godMode";
import type {
  LeadFailoverResult,
  LeadMessageRequest,
  LeadThread,
  LeadTurnResponse,
} from "../domain/lead";
import type {
  OnboardingProgressEvent,
  OnboardingReport,
  OnboardingRequest,
} from "../domain/onboarding";
import type {
  BatchRunReport,
  BatchRunRequest,
  ImprovementProposal,
  SkillSyncReport,
  TelemetryOverview,
} from "../domain/orchestrator";
import type {
  ImportFormat,
  ImportSummary,
  KanbanFilter,
  KanbanStatus,
  MemoryDocument,
  MoveTaskOutcome,
  NewTaskInput,
  Project,
  ProjectPhase,
  RegisterProjectCommand,
  Task,
} from "../domain/portfolio";
import type {
  FailoverResult,
  LaunchPlan,
  LaunchTaskInput,
  QuotaState,
  SessionLogEntry,
  SessionRecord,
  VerificationOutcome,
} from "../domain/session";
import type {
  AppSettings,
  ProviderReadiness,
  UpdateInfo,
  McpServerSpec,
} from "../domain/settings";
import type {
  TriageSessionRequest,
  TriageSessionResponse,
} from "../domain/triage";

export type IpcInvoker = <T>(
  command: string,
  args?: Record<string, unknown>,
) => Promise<T>;

export type EventSubscriber = <T>(
  event: string,
  handler: (payload: T) => void,
) => Promise<() => void>;

const defaultEventSubscriber: EventSubscriber = (event, handler) =>
  listen(event, (ev) => handler(ev.payload as never));

type DragDropSubscriber = (
  handler: (event: { payload: DragDropEvent }) => void,
) => Promise<() => void>;

const defaultDragDropSubscriber: DragDropSubscriber = (handler) =>
  getCurrentWebview().onDragDropEvent(handler);

/**
 * macOS `wry` reports drag positions in logical points (CSS pixels) even though
 * Tauri types them as physical, so they are deliberately not rescaled.
 */
function toFileDropEvent(payload: DragDropEvent): FileDropEvent {
  if (payload.type === "leave") return { type: "leave" };
  const { x, y } = payload.position;
  return payload.type === "drop"
    ? { type: "drop", paths: payload.paths, x, y }
    : { type: "over", x, y };
}

export class TauriSystemAdapter implements SystemPort {
  private readonly call: IpcInvoker;
  private readonly subscribe: EventSubscriber;
  private readonly subscribeDragDrop: DragDropSubscriber;

  constructor(
    call: IpcInvoker = invoke,
    subscribe: EventSubscriber = defaultEventSubscriber,
    subscribeDragDrop: DragDropSubscriber = defaultDragDropSubscriber,
  ) {
    this.call = call;
    this.subscribe = subscribe;
    this.subscribeDragDrop = subscribeDragDrop;
  }

  getHealth(): Promise<HealthSummary> {
    return this.call<HealthSummary>("get_health");
  }

  recommendRouting(
    complexity: TaskComplexity,
    providers?: ProviderProfile[],
  ): Promise<ModelRecommendation> {
    return this.call<ModelRecommendation>("recommend_routing", {
      complexity,
      providers: providers ?? null,
    });
  }

  listProjects(): Promise<Project[]> {
    return this.call<Project[]>("cmd_list_projects");
  }

  registerMcpServer(server: McpServerSpec): Promise<McpServerSpec[]> {
    return this.call<McpServerSpec[]>("cmd_register_mcp_server", { server });
  }

  removeMcpServer(name: string): Promise<McpServerSpec[]> {
    return this.call<McpServerSpec[]>("cmd_remove_mcp_server", { name });
  }

  previewConventions(): Promise<ConventionsRefreshReport[]> {
    return this.call<ConventionsRefreshReport[]>("cmd_preview_conventions");
  }

  refreshConventions(projectIds: string[]): Promise<ConventionsRefreshReport[]> {
    return this.call<ConventionsRefreshReport[]>("cmd_refresh_conventions", { projectIds });
  }

  registerProject(command: RegisterProjectCommand): Promise<Project> {
    return this.call<Project>("cmd_register_project", { command });
  }

  onboardWorkspace(request: OnboardingRequest): Promise<OnboardingReport> {
    return this.call<OnboardingReport>("cmd_onboard_workspace", { request });
  }

  pickWorkspaceDirectory(): Promise<string | null> {
    return this.call<string | null>("cmd_pick_workspace_directory");
  }

  onOnboardingProgress(
    handler: (event: OnboardingProgressEvent) => void,
  ): Promise<() => void> {
    return this.subscribe<OnboardingProgressEvent>(
      "onboarding-progress",
      handler,
    );
  }

  changeProjectPhase(
    projectId: string,
    nextPhase: ProjectPhase,
  ): Promise<Project> {
    return this.call<Project>("cmd_change_project_phase", {
      projectId,
      nextPhase,
    });
  }

  listTasks(filter: KanbanFilter): Promise<Task[]> {
    return this.call<Task[]>("cmd_list_tasks", { filter });
  }

  createTask(
    input: NewTaskInput,
    attachmentPaths: string[] = [],
  ): Promise<Task> {
    return this.call<Task>("cmd_create_task", { input, attachmentPaths });
  }

  async deleteTask(taskId: string): Promise<void> {
    await this.call<void>("cmd_delete_task", { taskId });
  }

  async reorderTasks(taskId: string, toIndex: number): Promise<void> {
    await this.call<void>("cmd_reorder_tasks", { taskId, toIndex });
  }

  removeTaskAttachment(taskId: string, storedPath: string): Promise<Task> {
    return this.call<Task>("cmd_remove_task_attachment", {
      taskId,
      storedPath,
    });
  }

  previewImageSources(paths: string[]): Promise<ImageSourcePreview[]> {
    return this.call<ImageSourcePreview[]>("cmd_preview_image_sources", {
      paths,
    });
  }

  taskAttachmentPreview(taskId: string, storedPath: string): Promise<string> {
    return this.call<string>("cmd_task_attachment_preview", {
      taskId,
      storedPath,
    });
  }

  pickImageFiles(): Promise<string[]> {
    return this.call<string[]>("cmd_pick_image_files");
  }

  triageTaskTurn(
    request: TriageSessionRequest,
  ): Promise<TriageSessionResponse> {
    return this.call<TriageSessionResponse>("cmd_triage_task_turn", {
      request,
    });
  }

  moveTask(taskId: string, nextStatus: KanbanStatus): Promise<MoveTaskOutcome> {
    return this.call<MoveTaskOutcome>("cmd_move_task", { taskId, nextStatus });
  }

  blockTask(taskId: string, reason: string): Promise<Task> {
    return this.call<Task>("cmd_block_task", { taskId, reason });
  }

  unblockTask(taskId: string): Promise<Task> {
    return this.call<Task>("cmd_unblock_task", { taskId });
  }

  importTasks(
    projectId: string,
    filePath: string,
    format: ImportFormat,
  ): Promise<ImportSummary> {
    return this.call<ImportSummary>("cmd_import_tasks", {
      projectId,
      filePath,
      format,
    });
  }

  readMemory(projectId: string): Promise<MemoryDocument> {
    return this.call<MemoryDocument>("cmd_read_memory", { projectId });
  }

  bootstrapMemory(
    projectId: string,
    overwrite: boolean,
  ): Promise<MemoryDocument> {
    return this.call<MemoryDocument>("cmd_bootstrap_memory", {
      projectId,
      overwrite,
    });
  }

  saveMemory(projectId: string, content: string): Promise<MemoryDocument> {
    return this.call<MemoryDocument>("cmd_save_memory", { projectId, content });
  }

  exportKanban(projectId: string): Promise<string> {
    return this.call<string>("cmd_export_kanban", { projectId });
  }

  prepareTaskLaunch(input: LaunchTaskInput): Promise<LaunchPlan> {
    return this.call<LaunchPlan>("cmd_prepare_task_launch", { input });
  }

  launchTaskSession(input: LaunchTaskInput): Promise<SessionRecord> {
    return this.call<SessionRecord>("cmd_launch_task_session", { input });
  }

  listSessions(projectId?: string | null): Promise<SessionRecord[]> {
    return this.call<SessionRecord[]>("cmd_list_sessions", {
      projectId: projectId ?? null,
    });
  }

  readSessionLogs(
    sessionId: string,
    maxEntries?: number,
  ): Promise<SessionLogEntry[]> {
    return this.call<SessionLogEntry[]>("cmd_read_session_logs", {
      sessionId,
      maxEntries: maxEntries ?? null,
    });
  }

  tmuxCapturePane(tmuxSession: string): Promise<string> {
    return this.call<string>("cmd_tmux_capture_pane", { tmuxSession });
  }

  tmuxSendKeys(tmuxSession: string, input: string): Promise<void> {
    return this.call<void>("cmd_tmux_send_keys", { tmuxSession, input });
  }

  tmuxSendLiteral(tmuxSession: string, text: string): Promise<void> {
    return this.call<void>("cmd_tmux_send_literal", { tmuxSession, text });
  }

  tmuxSendSpecialKey(tmuxSession: string, key: string): Promise<void> {
    return this.call<void>("cmd_tmux_send_special_key", { tmuxSession, key });
  }

  tmuxOpenInTerminal(tmuxSession: string): Promise<void> {
    return this.call<void>("cmd_tmux_open_in_terminal", { tmuxSession });
  }

  openExternalUrl(url: string): Promise<void> {
    return this.call<void>("cmd_open_external_url", { url });
  }

  writeClipboardText(text: string): Promise<void> {
    return this.call<void>("cmd_write_clipboard_text", { text });
  }

  checkUpdate(): Promise<UpdateInfo> {
    return this.call<UpdateInfo>("cmd_check_update");
  }

  installUpdate(): Promise<boolean> {
    return this.call<boolean>("cmd_install_update");
  }

  ptyAttach(tmuxSession: string, cols: number, rows: number): Promise<void> {
    return this.call<void>("cmd_pty_attach", { tmuxSession, cols, rows });
  }

  ptyWrite(tmuxSession: string, data: string): Promise<void> {
    return this.call<void>("cmd_pty_write", { tmuxSession, data });
  }

  ptyResize(tmuxSession: string, cols: number, rows: number): Promise<void> {
    return this.call<void>("cmd_pty_resize", { tmuxSession, cols, rows });
  }

  ptyDetach(tmuxSession: string): Promise<void> {
    return this.call<void>("cmd_pty_detach", { tmuxSession });
  }

  onPtyData(
    handler: (session: string, data: string) => void,
  ): Promise<() => void> {
    return this.subscribe<{ session: string; data: string }>(
      "pty-data",
      (payload) => handler(payload.session, payload.data),
    );
  }

  onPtyExit(handler: (session: string) => void): Promise<() => void> {
    return this.subscribe<{ session: string }>("pty-exit", (payload) =>
      handler(payload.session),
    );
  }

  onFileDrop(handler: (event: FileDropEvent) => void): Promise<() => void> {
    return this.subscribeDragDrop(({ payload }) =>
      handler(toFileDropEvent(payload)),
    );
  }

  onPtyNeedsInput(
    handler: (session: string, reason: string) => void,
  ): Promise<() => void> {
    return this.subscribe<{ session: string; reason: string }>(
      "pty-needs-input",
      (payload) => handler(payload.session, payload.reason),
    );
  }

  getAppearance(): Promise<AppearanceSettings> {
    return this.call<AppearanceSettings>("cmd_get_appearance");
  }

  saveAppearance(appearance: AppearanceSettings): Promise<AppearanceSettings> {
    return this.call<AppearanceSettings>("cmd_save_appearance", { appearance });
  }

  getLayout(): Promise<LayoutSettings> {
    return this.call<LayoutSettings>("cmd_get_layout");
  }

  saveLayout(layout: LayoutSettings): Promise<LayoutSettings> {
    return this.call<LayoutSettings>("cmd_save_layout", { layout });
  }

  listSystemFonts(): Promise<FontFamily[]> {
    return this.call<FontFamily[]>("cmd_list_system_fonts");
  }

  getSettings(): Promise<AppSettings> {
    return this.call<AppSettings>("cmd_get_settings");
  }

  saveSettings(settings: AppSettings): Promise<AppSettings> {
    return this.call<AppSettings>("cmd_save_settings", { settings });
  }

  checkProvidersReadiness(): Promise<ProviderReadiness[]> {
    return this.call<ProviderReadiness[]>("cmd_check_providers_readiness");
  }

  ptyAttachSignin(
    providerId: string,
    cols: number,
    rows: number,
  ): Promise<string> {
    return this.call<string>("cmd_pty_attach_signin", {
      providerId,
      cols,
      rows,
    });
  }

  listQuotas(): Promise<QuotaState[]> {
    return this.call<QuotaState[]>("cmd_list_quotas");
  }

  syncLiveQuotas(): Promise<QuotaState[]> {
    return this.call<QuotaState[]>("cmd_sync_live_quotas");
  }

  setProviderQuota(
    providerId: string,
    availablePct: number,
    weeklyPct?: number | null,
  ): Promise<QuotaState> {
    return this.call<QuotaState>("cmd_set_provider_quota", {
      providerId,
      availablePct,
      weeklyPct: weeklyPct ?? null,
    });
  }

  failoverSession(sessionId: string): Promise<FailoverResult> {
    return this.call<FailoverResult>("cmd_failover_session", { sessionId });
  }

  verifySessionGate(sessionId: string): Promise<VerificationOutcome> {
    return this.call<VerificationOutcome>("cmd_verify_session_gate", {
      sessionId,
    });
  }

  getGodModeOverview(): Promise<GodModeOverview> {
    return this.call<GodModeOverview>("cmd_god_mode_overview");
  }

  setGodModeEnabled(enabled: boolean): Promise<GodModeSnapshot> {
    return this.call<GodModeSnapshot>("cmd_set_god_mode_enabled", { enabled });
  }

  setGodModeLimit(limit: number): Promise<GodModeSnapshot> {
    return this.call<GodModeSnapshot>("cmd_set_god_mode_limit", { limit });
  }

  stopAllGodMode(): Promise<StopAllReport> {
    return this.call<StopAllReport>("cmd_god_mode_stop_all");
  }

  suspendGodModeSession(sessionId: string): Promise<SessionRecord> {
    return this.call<SessionRecord>("cmd_god_mode_suspend_session", {
      sessionId,
    });
  }

  answerInputRequest(requestId: string, answer: string): Promise<InputRequest> {
    return this.call<InputRequest>("cmd_answer_input_request", {
      requestId,
      answer,
    });
  }

  setProjectGodModeExcluded(
    projectId: string,
    excluded: boolean,
  ): Promise<string[]> {
    return this.call<string[]>("cmd_set_project_god_mode_excluded", {
      projectId,
      excluded,
    });
  }

  onGodModeChanged(
    handler: (snapshot: GodModeSnapshot) => void,
  ): Promise<() => void> {
    return this.subscribe<GodModeSnapshot>("god-mode-changed", handler);
  }

  runAutonomousBatch(request: BatchRunRequest): Promise<BatchRunReport> {
    return this.call<BatchRunReport>("cmd_run_autonomous_batch", { request });
  }

  getTelemetryOverview(): Promise<TelemetryOverview> {
    return this.call<TelemetryOverview>("cmd_get_telemetry_overview");
  }

  evaluateProposals(): Promise<ImprovementProposal[]> {
    return this.call<ImprovementProposal[]>("cmd_evaluate_proposals");
  }

  decideProposal(
    proposalId: string,
    approve: boolean,
  ): Promise<ImprovementProposal> {
    return this.call<ImprovementProposal>("cmd_decide_proposal", {
      proposalId,
      approve,
    });
  }

  migrateProjectHandoffs(projectId: string): Promise<number> {
    return this.call<number>("cmd_migrate_project_handoffs", { projectId });
  }

  syncProjectSkills(projectId: string): Promise<SkillSyncReport> {
    return this.call<SkillSyncReport>("cmd_sync_project_skills", { projectId });
  }

  readLeadThread(projectId: string): Promise<LeadThread> {
    return this.call<LeadThread>("cmd_read_lead_thread", { projectId });
  }

  saveLeadThread(projectId: string, markdown: string): Promise<LeadThread> {
    return this.call<LeadThread>("cmd_save_lead_thread", {
      projectId,
      markdown,
    });
  }

  sendLeadMessage(request: LeadMessageRequest): Promise<LeadTurnResponse> {
    return this.call<LeadTurnResponse>("cmd_send_lead_message", { request });
  }

  failoverLead(
    projectId: string,
    targetProviderId?: string | null,
  ): Promise<LeadFailoverResult> {
    return this.call<LeadFailoverResult>("cmd_failover_lead", {
      projectId,
      targetProviderId: targetProviderId ?? null,
    });
  }

  reportSubagentToLead(
    projectId: string,
    taskId: string,
    sessionId: string | null,
    message: string,
  ): Promise<LeadThread> {
    return this.call<LeadThread>("cmd_report_subagent_to_lead", {
      projectId,
      taskId,
      sessionId,
      message,
    });
  }
}
