import type { ConventionsRefreshReport } from "../domain/conventions";
import type {
  AppearanceSettings,
  FontFamily,
} from "../domain/appearance";
import type { LayoutSettings } from "../domain/layout";
import type {
  HealthSummary,
  ModelRecommendation,
  ProviderProfile,
  TaskComplexity,
} from "../domain/health";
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
import type { ImageSourcePreview } from "../domain/attachments";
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

/** Narrow application port bridging the UI to Kleiber's Rust core. */
export interface SystemPort {
  getHealth(): Promise<HealthSummary>;
  recommendRouting(
    complexity: TaskComplexity,
    providers?: ProviderProfile[],
  ): Promise<ModelRecommendation>;
  listProjects(): Promise<Project[]>;
  /** Adds or replaces one MCP catalog entry and returns the saved catalog. */
  registerMcpServer(server: McpServerSpec): Promise<McpServerSpec[]>;
  removeMcpServer(name: string): Promise<McpServerSpec[]>;
  previewConventions(): Promise<ConventionsRefreshReport[]>;
  refreshConventions(projectIds: string[]): Promise<ConventionsRefreshReport[]>;
  registerProject(command: RegisterProjectCommand): Promise<Project>;
  onboardWorkspace(request: OnboardingRequest): Promise<OnboardingReport>;
  pickWorkspaceDirectory(): Promise<string | null>;
  onOnboardingProgress(
    handler: (event: OnboardingProgressEvent) => void,
  ): Promise<() => void>;
  changeProjectPhase(
    projectId: string,
    nextPhase: ProjectPhase,
  ): Promise<Project>;
  listTasks(filter: KanbanFilter): Promise<Task[]>;
  createTask(input: NewTaskInput, attachmentPaths?: string[]): Promise<Task>;
  deleteTask(taskId: string): Promise<void>;
  /** Moves a task to `toIndex` among the tasks of its project that share its status. */
  reorderTasks(taskId: string, toIndex: number): Promise<void>;
  removeTaskAttachment(taskId: string, storedPath: string): Promise<Task>;
  previewImageSources(paths: string[]): Promise<ImageSourcePreview[]>;
  taskAttachmentPreview(taskId: string, storedPath: string): Promise<string>;
  pickImageFiles(): Promise<string[]>;
  triageTaskTurn(
    request: TriageSessionRequest,
  ): Promise<TriageSessionResponse>;
  moveTask(taskId: string, nextStatus: KanbanStatus): Promise<MoveTaskOutcome>;
  blockTask(taskId: string, reason: string): Promise<Task>;
  unblockTask(taskId: string): Promise<Task>;
  importTasks(
    projectId: string,
    filePath: string,
    format: ImportFormat,
  ): Promise<ImportSummary>;
  readMemory(projectId: string): Promise<MemoryDocument>;
  bootstrapMemory(
    projectId: string,
    overwrite: boolean,
  ): Promise<MemoryDocument>;
  saveMemory(projectId: string, content: string): Promise<MemoryDocument>;
  exportKanban(projectId: string): Promise<string>;
  prepareTaskLaunch(input: LaunchTaskInput): Promise<LaunchPlan>;
  launchTaskSession(input: LaunchTaskInput): Promise<SessionRecord>;
  listSessions(projectId?: string | null): Promise<SessionRecord[]>;
  readSessionLogs(
    sessionId: string,
    maxEntries?: number,
  ): Promise<SessionLogEntry[]>;
  tmuxCapturePane(tmuxSession: string): Promise<string>;
  tmuxSendKeys(tmuxSession: string, input: string): Promise<void>;
  tmuxSendLiteral(tmuxSession: string, text: string): Promise<void>;
  tmuxSendSpecialKey(tmuxSession: string, key: string): Promise<void>;
  tmuxOpenInTerminal(tmuxSession: string): Promise<void>;
  openExternalUrl(url: string): Promise<void>;
  writeClipboardText(text: string): Promise<void>;
  checkUpdate(): Promise<UpdateInfo>;
  installUpdate(): Promise<boolean>;
  ptyAttach(tmuxSession: string, cols: number, rows: number): Promise<void>;
  ptyWrite(tmuxSession: string, data: string): Promise<void>;
  ptyResize(tmuxSession: string, cols: number, rows: number): Promise<void>;
  ptyDetach(tmuxSession: string): Promise<void>;
  onPtyData(handler: (session: string, data: string) => void): Promise<() => void>;
  onPtyExit(handler: (session: string) => void): Promise<() => void>;
  onFileDrop(handler: (event: FileDropEvent) => void): Promise<() => void>;
  onPtyNeedsInput(
    handler: (session: string, reason: string) => void,
  ): Promise<() => void>;
  getAppearance(): Promise<AppearanceSettings>;
  saveAppearance(appearance: AppearanceSettings): Promise<AppearanceSettings>;
  getLayout(): Promise<LayoutSettings>;
  saveLayout(layout: LayoutSettings): Promise<LayoutSettings>;
  listSystemFonts(): Promise<FontFamily[]>;
  getSettings(): Promise<AppSettings>;
  saveSettings(settings: AppSettings): Promise<AppSettings>;
  checkProvidersReadiness(): Promise<ProviderReadiness[]>;
  ptyAttachSignin(
    providerId: string,
    cols: number,
    rows: number,
  ): Promise<string>;
  listQuotas(): Promise<QuotaState[]>;
  syncLiveQuotas(): Promise<QuotaState[]>;
  setProviderQuota(
    providerId: string,
    availablePct: number,
    weeklyPct?: number | null,
  ): Promise<QuotaState>;
  failoverSession(sessionId: string): Promise<FailoverResult>;
  verifySessionGate(sessionId: string): Promise<VerificationOutcome>;
  runAutonomousBatch(request: BatchRunRequest): Promise<BatchRunReport>;
  getTelemetryOverview(): Promise<TelemetryOverview>;
  evaluateProposals(): Promise<ImprovementProposal[]>;
  decideProposal(
    proposalId: string,
    approve: boolean,
  ): Promise<ImprovementProposal>;
  syncProjectSkills(projectId: string): Promise<SkillSyncReport>;
  /** Moves legacy `docs/handoffs/` files into `~/.kleiber/handoffs/`; resolves to how many moved. */
  migrateProjectHandoffs(projectId: string): Promise<number>;
  getGodModeOverview(): Promise<GodModeOverview>;
  setGodModeEnabled(enabled: boolean): Promise<GodModeSnapshot>;
  setGodModeLimit(limit: number): Promise<GodModeSnapshot>;
  stopAllGodMode(): Promise<StopAllReport>;
  suspendGodModeSession(sessionId: string): Promise<SessionRecord>;
  answerInputRequest(requestId: string, answer: string): Promise<InputRequest>;
  setProjectGodModeExcluded(
    projectId: string,
    excluded: boolean,
  ): Promise<string[]>;
  onGodModeChanged(
    handler: (snapshot: GodModeSnapshot) => void,
  ): Promise<() => void>;
  readLeadThread(projectId: string): Promise<LeadThread>;
  saveLeadThread(projectId: string, markdown: string): Promise<LeadThread>;
  sendLeadMessage(request: LeadMessageRequest): Promise<LeadTurnResponse>;
  failoverLead(
    projectId: string,
    targetProviderId?: string | null,
  ): Promise<LeadFailoverResult>;
  reportSubagentToLead(
    projectId: string,
    taskId: string,
    sessionId: string | null,
    message: string,
  ): Promise<LeadThread>;
}
