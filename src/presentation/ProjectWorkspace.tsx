import { groupPosition } from "../domain/taskOrder";
import { RhythmSwitch } from "./RhythmSwitch";
import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  describeSessionWorktree,
  type LiveSessionTab,
  type SharedWorkspaceNotice,
  type TaskRowPresentation,
  describeMcpSelection,
} from "../domain/conductorStage";
import type { GodModeIndicator, InputRequest } from "../domain/godMode";
import type { ProviderProfile } from "../domain/health";
import {
  buildProjectActivitySummary,
  type LeadThread,
} from "../domain/lead";
import {
  describeCompletion,
  type MemoryDocument,
  type Project,
  type ProjectPhase,
  type Task,
} from "../domain/portfolio";
import type {
  ExecutionMode,
  LaunchPlan,
  SessionLogEntry,
  SessionRecord,
  VerificationOutcome,
} from "../domain/session";
import { stripAnsi } from "../domain/sessionLogs";
import type { PreferredTerminal } from "../domain/settings";
import type { FileDropEvent } from "../domain/terminalDrop";
import { ConductorStage } from "./ConductorStage";
import { Spinner, type BusyActionKey } from "./Spinner";

export type InspectorTab = "tasks" | "terminal" | "memory";

interface ProjectWorkspaceProps {
  project: Project;
  leadThread: LeadThread | null;
  memory: MemoryDocument | null;
  tasks: Task[];
  nowRows: TaskRowPresentation[];
  doneRows: TaskRowPresentation[];
  activeRow: TaskRowPresentation | null;
  sessions: SessionRecord[];
  openInputRequests: InputRequest[];
  providers: ProviderProfile[];
  godMode: GodModeIndicator;
  inspectorTab: InspectorTab;
  inspectorOpen: boolean;
  sendingLead: boolean;
  failingOverLead: boolean;
  // Subagent terminal / ConductorStage props
  launchPlan: LaunchPlan | null;
  planError?: string | null;
  viewingEarlierSession?: boolean;
  preferredTerminal: PreferredTerminal;
  effectiveTheme: "dark" | "light";
  rhythm: ExecutionMode;
  providerOverride: string;
  capabilitiesText: string;
  launching: boolean;
  busyKey: BusyActionKey | null;
  busyLabel: string | null;
  sessionLogs: SessionLogEntry[];
  liveSessionTabs: LiveSessionTab[];
  sharedWorkspaceNotice: SharedWorkspaceNotice | null;
  waitingForInputReason: string | null;
  lastVerification: VerificationOutcome | null;
  // Handlers
  onChangeInspectorTab: (tab: InspectorTab) => void;
  onToggleInspectorOpen: () => void;
  onSelectTask: (taskId: string, openTerminal?: boolean) => void;
  onSendLeadMessage: (
    message: string,
    providerOverride?: string | null,
    attachmentPaths?: string[],
  ) => Promise<boolean>;
  onFailoverLead: (targetProviderId?: string | null) => Promise<void>;
  onSaveLeadThread: (markdown: string) => Promise<void>;
  onPickLeadImages: () => Promise<string[]>;
  onReportSubagentToLead: (
    taskId: string,
    sessionId: string | null,
    message: string,
  ) => Promise<void>;
  onAnswerInputRequest: (requestId: string, answer: string) => Promise<void>;
  onOpenNewTask: () => void;
  onOpenAutopilot: () => void;
  // Memory & workspace handlers
  onBootstrapMemory: (projectId: string) => Promise<void>;
  onSaveMemory: (projectId: string, content: string) => Promise<void>;
  onChangePhase: (projectId: string, phase: ProjectPhase) => Promise<void>;
  onOpenWorkspaceDrawer: () => void;
  // ConductorStage pass-through
  onRetryPlan?: () => void;
  onShowLatestSession?: () => void;
  onChangeRhythm: (mode: ExecutionMode) => void;
  onReorderTask: (taskId: string, toIndex: number) => void;
  onSelectLiveTab: (tab: LiveSessionTab) => void;
  onChangeProviderOverride: (providerId: string) => void;
  onChangeCapabilities: (text: string) => void;
  onLaunchSession: (initialMessage?: string) => Promise<void>;
  onResumeSession: (initialMessage?: string) => Promise<void>;
  onUnblockTask: (taskId: string) => Promise<void>;
  onBlockTask: (taskId: string, reason: string) => Promise<void>;
  onMarkDone: (taskId: string) => Promise<void>;
  onVerifyGate: (sessionId: string) => Promise<void>;
  onFailoverSession: (sessionId: string) => Promise<void>;
  onOpenTmuxTerminal: (tmuxSession: string) => Promise<void>;
  onPtyAttach: (tmuxSession: string, cols: number, rows: number) => Promise<void>;
  onPtyWrite: (tmuxSession: string, data: string) => Promise<void>;
  onPtyResize: (tmuxSession: string, cols: number, rows: number) => Promise<void>;
  onPtyDetach: (tmuxSession: string) => Promise<void>;
  onOpenUrl: (url: string) => Promise<void>;
  onCopyText: (text: string) => Promise<void>;
  onPtySubscribeData: (
    handler: (session: string, data: string) => void,
  ) => Promise<() => void>;
  onPtySubscribeExit: (handler: (session: string) => void) => Promise<() => void>;
  onSubscribeFileDrop: (
    handler: (event: FileDropEvent) => void,
  ) => Promise<() => void>;
  onLoadAttachmentPreview: (taskId: string, storedPath: string) => Promise<string>;
  onRemoveAttachment: (taskId: string, storedPath: string) => Promise<void>;
  onDeleteTask: (taskId: string) => Promise<void>;
}

/** What the operator is preparing for one project's Lead. */
interface LeadDraft {
  text: string;
  provider: string;
  attachments: string[];
}

const EMPTY_LEAD_DRAFT: LeadDraft = { text: "", provider: "", attachments: [] };

const MINI_BTN =
  "inline-flex h-[26px] items-center gap-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 text-ui-11 font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)] disabled:opacity-40";

function InlineSubagentCard({
  task,
  session,
  openRequest,
  onOpenTerminal,
  onAnswerRequest,
  onMarkDone,
}: {
  task: Task;
  session: SessionRecord | null;
  openRequest: InputRequest | null;
  onOpenTerminal: (taskId: string) => void;
  onAnswerRequest: (requestId: string, answer: string) => Promise<void>;
  onMarkDone: (taskId: string) => Promise<void>;
}) {
  const [reply, setReply] = useState("");
  const worktree = describeSessionWorktree(session);
  const isRunning = session?.status === "running";
  const isDone = task.status === "done";
  const completion = describeCompletion(task);
  const needsYou = Boolean(openRequest) || task.status === "awaiting_decision";

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!openRequest || !reply.trim()) return;
    await onAnswerRequest(openRequest.id, reply.trim());
    setReply("");
  }

  return (
    <div
      className={`rounded-[10px] border p-3.5 ${
        needsYou
          ? "border-[var(--amber)]/60 bg-[var(--bg-card)]"
          : "border-[var(--border)] bg-[var(--bg-sidebar)]"
      }`}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate text-ui-12h font-semibold text-[var(--ink-primary)]">
            {task.title}
          </span>
          {isDone ? (
            <span
              className={`kleiber-mono text-ui-10h ${
                completion.gatePassed
                  ? "text-[var(--green)]"
                  : "text-[var(--ink-muted)]"
              }`}
            >
              ✓ {completion.label}
            </span>
          ) : needsYou ? (
            <span className="kleiber-mono text-ui-10h text-[var(--amber)]">
              ● Needs you
            </span>
          ) : isRunning ? (
            <span className="kleiber-mono inline-flex items-center gap-1 text-ui-10h text-[var(--blue)]">
              <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-[var(--blue)]" />
              Running
            </span>
          ) : (
            <span className="kleiber-mono text-ui-10h text-[var(--ink-muted)]">
              Ready
            </span>
          )}
        </div>
        <button
          type="button"
          onClick={() => onOpenTerminal(task.id)}
          className={MINI_BTN}
        >
          Terminal ↗
        </button>
      </div>

      <div className="kleiber-mono mt-1 flex flex-wrap items-center gap-1.5 text-ui-10h text-[var(--ink-muted)]">
        {session && (
          <span>
            {session.provider_name.split(" (")[0]} · {session.model}
          </span>
        )}
        {worktree && (
          <>
            <span>·</span>
            <span className="text-[var(--blue)]">{worktree.branch}</span>
          </>
        )}
        {session && (
          <>
            <span>·</span>
            <span>
              {
                describeMcpSelection(
                  session.provider_kind,
                  session.allowed_mcps,
                ).label
              }
            </span>
          </>
        )}
      </div>

      {session?.output_summary && (
        <p className="mt-1 truncate text-ui-11 text-[var(--ink-body)]">
          {stripAnsi(session.output_summary)}
        </p>
      )}

      {needsYou && (
        <div className="mt-2.5 border-t border-[var(--border)] pt-2.5">
          <p className="whitespace-pre-wrap text-ui-11h text-[var(--ink-primary)]">
            {stripAnsi(
              openRequest?.question ??
                task.blocked_by ??
                "Waiting for your decision.",
            )}
          </p>
          {openRequest ? (
            <form onSubmit={submit} className="mt-2 flex flex-wrap gap-1.5">
              <input
                aria-label={`Subagent reply for ${task.id}`}
                value={reply}
                onChange={(e) => setReply(e.target.value)}
                placeholder={
                  isRunning && session?.tmux_session
                    ? "Send directly to subagent terminal..."
                    : "Reply & re-queue..."
                }
                className="min-w-[160px] flex-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-12 text-[var(--ink-primary)]"
              />
              <button
                type="submit"
                disabled={!reply.trim()}
                className="h-[26px] rounded-[5px] bg-[var(--btn-primary-bg)] px-2.5 text-ui-11 font-medium text-[var(--btn-primary-ink)] disabled:opacity-40"
              >
                {isRunning && session?.tmux_session ? "Reply & Send" : "Reply"}
              </button>
              <button
                type="button"
                onClick={() => void onMarkDone(task.id)}
                className={MINI_BTN}
              >
                Mark Done
              </button>
            </form>
          ) : (
            <div className="mt-2 flex gap-1.5">
              <button
                type="button"
                onClick={() => onOpenTerminal(task.id)}
                className={MINI_BTN}
              >
                Open terminal
              </button>
              <button
                type="button"
                onClick={() => void onMarkDone(task.id)}
                className={MINI_BTN}
              >
                Mark Done
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

/**
 * Kleiber v0.2.0 primary project view:
 * - Center: single live conversational Project Lead thread (or Project Home when empty)
 *   with inline subagent terminal cards, direct subagent launching, and 1-click Lead failover.
 * - Right (collapsible): Tasks / live embedded Terminal / local Markdown Memory inspector.
 */
export function ProjectWorkspace({
  project,
  leadThread,
  memory,
  tasks,
  nowRows,
  doneRows,
  activeRow,
  sessions,
  openInputRequests,
  providers,
  godMode,
  inspectorTab,
  inspectorOpen,
  sendingLead,
  failingOverLead,
  launchPlan,
  planError = null,
  viewingEarlierSession = false,
  preferredTerminal,
  effectiveTheme,
  rhythm,
  providerOverride,
  capabilitiesText,
  launching,
  busyKey,
  busyLabel,
  sessionLogs,
  liveSessionTabs,
  sharedWorkspaceNotice,
  waitingForInputReason,
  lastVerification,
  onChangeInspectorTab,
  onToggleInspectorOpen,
  onSelectTask,
  onSendLeadMessage,
  onFailoverLead,
  onSaveLeadThread,
  onPickLeadImages,
  onReportSubagentToLead,
  onAnswerInputRequest,
  onOpenNewTask,
  onOpenAutopilot,
  onBootstrapMemory,
  onSaveMemory,
  onChangePhase,
  onOpenWorkspaceDrawer,
  onRetryPlan,
  onShowLatestSession,
  onChangeRhythm,
  onReorderTask,
  onSelectLiveTab,
  onChangeProviderOverride,
  onChangeCapabilities,
  onLaunchSession,
  onResumeSession,
  onUnblockTask,
  onBlockTask,
  onMarkDone,
  onVerifyGate,
  onFailoverSession,
  onOpenTmuxTerminal,
  onPtyAttach,
  onPtyWrite,
  onPtyResize,
  onPtyDetach,
  onOpenUrl,
  onCopyText,
  onPtySubscribeData,
  onPtySubscribeExit,
  onSubscribeFileDrop,
  onLoadAttachmentPreview,
  onRemoveAttachment,
  onDeleteTask,
}: ProjectWorkspaceProps) {
  const [leadDrafts, setLeadDrafts] = useState<Record<string, LeadDraft>>({});
  const {
    text: leadInput,
    provider: leadProviderOverride,
    attachments: leadAttachments,
  } = leadDrafts[project.id] ?? EMPTY_LEAD_DRAFT;
  const updateLeadDraft = (change: (draft: LeadDraft) => Partial<LeadDraft>) =>
    setLeadDrafts((prev) => {
      const draft = prev[project.id] ?? EMPTY_LEAD_DRAFT;
      return { ...prev, [project.id]: { ...draft, ...change(draft) } };
    });
  const [memoryDraft, setMemoryDraft] = useState(memory?.content ?? "");
  const [threadDraft, setThreadDraft] = useState(leadThread?.raw_markdown ?? "");
  const [taskSubTab, setTaskSubTab] = useState<"active" | "done">("active");
  const [reportText, setReportText] = useState("");
  const [wideTerminal, setWideTerminal] = useState(false);
  const threadEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setMemoryDraft(memory?.content ?? "");
  }, [memory?.content, project.id]);

  useEffect(() => {
    setThreadDraft(leadThread?.raw_markdown ?? "");
  }, [leadThread?.raw_markdown, project.id]);

  useEffect(() => {
    if (typeof threadEndRef.current?.scrollIntoView === "function") {
      threadEndRef.current.scrollIntoView({ behavior: "smooth" });
    }
  }, [leadThread?.messages.length]);

  const summary = useMemo(
    () =>
      buildProjectActivitySummary(
        project.id,
        tasks,
        sessions,
        openInputRequests,
      ),
    [openInputRequests, project.id, sessions, tasks],
  );

  const activeLeadProvider = useMemo(() => {
    const chosenId = leadProviderOverride || leadThread?.active_provider_id;
    const found = providers.find((p) => p.id === chosenId && p.enabled);
    if (found) return found.display_name.split(" (")[0] ?? found.display_name;
    const first = providers.find((p) => p.enabled);
    return first ? (first.display_name.split(" (")[0] ?? first.display_name) : "Auto";
  }, [leadProviderOverride, leadThread?.active_provider_id, providers]);

  const projectTasks = useMemo(
    () => tasks.filter((t) => t.project_id === project.id),
    [project.id, tasks],
  );

  /** Moves a task one place among this project's tasks with the same status. */
  function moveTask(taskId: string, step: -1 | 1) {
    const position = groupPosition(projectTasks, taskId);
    const target = (position?.index ?? 0) + step;
    if (position && target >= 0 && target < position.size) {
      onReorderTask(taskId, target);
    }
  }

  const latestSessionFor = (taskId: string): SessionRecord | null =>
    sessions
      .filter((s) => s.task_id === taskId)
      .sort((a, b) => b.started_at_unix - a.started_at_unix)[0] ?? null;

  const openRequestFor = (taskId: string): InputRequest | null =>
    openInputRequests.find((r) => r.task_id === taskId && r.answer === null) ??
    null;

  async function handleLeadSubmit(e: FormEvent) {
    e.preventDefault();
    const text = leadInput.trim();
    if (!text || sendingLead) return;
    const imgs = [...leadAttachments];
    updateLeadDraft(() => ({ text: "", attachments: [] }));
    const sent = await onSendLeadMessage(text, leadProviderOverride || null, imgs);
    if (sent === false) {
      // Give the message back, unless a new one is already being written.
      updateLeadDraft((draft) =>
        draft.text || draft.attachments.length > 0
          ? {}
          : { text, attachments: imgs },
      );
    }
  }

  async function handleAttachImages() {
    const picked = await onPickLeadImages();
    if (picked.length > 0) {
      updateLeadDraft((draft) => ({
        attachments: [...draft.attachments, ...picked],
      }));
    }
  }

  async function handleReportSubmit(e: FormEvent) {
    e.preventDefault();
    if (!activeRow || !reportText.trim()) return;
    await onReportSubagentToLead(
      activeRow.task.id,
      activeRow.latestSession?.id ?? null,
      reportText.trim(),
    );
    setReportText("");
  }

  const messages = leadThread?.messages ?? [];
  const isEmptyThread = messages.length === 0;
  const firstNeedsYou = projectTasks.find(
    (t) =>
      t.status === "awaiting_decision" || Boolean(openRequestFor(t.id)),
  );
  const firstRunning = projectTasks.find(
    (t) => latestSessionFor(t.id)?.status === "running",
  );

  const inspectorWidthClass =
    inspectorTab === "terminal" && wideTerminal
      ? "w-[64%] min-w-[460px]"
      : "w-[440px] max-w-[48%] min-w-[340px]";

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-1 overflow-hidden bg-[var(--bg-stage)]">
      {/* CENTER: Single Live Project Lead Conversation */}
      <main className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <header className="flex h-[52px] shrink-0 items-center justify-between gap-2 border-b border-[var(--border)] px-5">
          <div className="flex min-w-0 items-center gap-2">
            <h1 className="truncate text-ui-14 font-semibold text-[var(--ink-primary)]">
              {project.name}
            </h1>
            <span
              data-testid="lead-provider-pill"
              className="kleiber-mono shrink-0 rounded-full border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-0.5 text-ui-10h text-[var(--ink-secondary)]"
            >
              Lead: <strong className="text-[var(--ink-primary)]">{activeLeadProvider}</strong>
            </span>
            <button
              type="button"
              disabled={failingOverLead || sendingLead}
              onClick={() => void onFailoverLead(null)}
              title="Switch Project Lead to the next provider using local Markdown memory"
              className="kleiber-mono inline-flex h-[24px] shrink-0 items-center gap-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 text-ui-10h text-[var(--amber)] transition hover:border-[var(--border-hover)] disabled:opacity-40"
            >
              {failingOverLead ? <Spinner /> : "↻"} Failover Lead
            </button>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onClick={() => {
                onChangeInspectorTab("memory");
                if (!inspectorOpen) onToggleInspectorOpen();
              }}
              className={MINI_BTN}
            >
              MEMORY.md
              {memory ? ` · ${memory.total_lines}L` : ""}
            </button>
            <button
              type="button"
              onClick={onOpenAutopilot}
              className={`${MINI_BTN} ${
                godMode.tone === "running"
                  ? "text-[var(--green)]"
                  : godMode.tone === "paused"
                    ? "text-[var(--amber)]"
                    : ""
              }`}
            >
              ● {godMode.label.replace("God Mode", "Autopilot")}
            </button>
            <button
              type="button"
              aria-label={inspectorOpen ? "Hide inspector" : "Show inspector"}
              onClick={onToggleInspectorOpen}
              className={MINI_BTN}
            >
              {inspectorOpen ? "Hide panel »" : "« Panel"}
            </button>
          </div>
        </header>

        {isEmptyThread ? (
          /* Project Home (ChatGPT Projects / Claude Cowork feel) */
          <div className="flex flex-1 flex-col items-center justify-center overflow-y-auto px-6 py-8">
            <div className="w-full max-w-2xl space-y-5">
              <div className="space-y-1.5">
                <div className="kleiber-mono flex flex-wrap items-center gap-2 text-ui-11 text-[var(--ink-muted)]">
                  <span>
                    {project.kind === "git_repository"
                      ? "Git repository"
                      : "Non-code workspace"}
                  </span>
                  <span>·</span>
                  <span>{summary.runningCount} running</span>
                  <span>·</span>
                  <span
                    className={
                      summary.needsYouCount > 0 ? "text-[var(--amber)]" : ""
                    }
                  >
                    {summary.needsYouCount} needs you
                  </span>
                  <span>·</span>
                  <span>{summary.upNextCount} up next</span>
                </div>
                <h2 className="text-[22px] font-semibold tracking-tight text-[var(--ink-primary)]">
                  {project.name}
                </h2>
                <p className="line-clamp-3 text-ui-13 leading-relaxed text-[var(--ink-body)]">
                  {leadThread?.summary ||
                    memory?.content
                      .split("\n")
                      .filter((l) => l.trim() && !l.startsWith("#"))
                      .slice(0, 2)
                      .join(" ") ||
                    "Chat with your Project Lead. It keeps memory in local Markdown files and spawns fresh-context subagent terminals to save tokens."}
                </p>
              </div>

              <form
                onSubmit={handleLeadSubmit}
                className="flex flex-col gap-3 rounded-[12px] border border-[var(--border)] bg-[var(--bg-composer)] p-4 transition focus-within:border-[var(--border-hover)]"
              >
                <input
                  aria-label="Message Project Lead"
                  value={leadInput}
                  onChange={(e) => updateLeadDraft(() => ({ text: e.target.value }))}
                  placeholder={`What should we work on in ${project.name}?`}
                  className="w-full bg-transparent text-ui-14 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:outline-none"
                />
                {leadAttachments.length > 0 && (
                  <div className="flex flex-wrap gap-1.5">
                    {leadAttachments.map((path) => {
                      const fileName = path.split("/").pop() ?? path;
                      return (
                        <span
                          key={path}
                          className="kleiber-mono inline-flex items-center gap-1 rounded border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10 text-[var(--ink-secondary)]"
                        >
                          {fileName}
                          <button
                            type="button"
                            aria-label={`Remove ${fileName}`}
                            onClick={() =>
                              updateLeadDraft((draft) => ({
                                attachments: draft.attachments.filter(
                                  (item) => item !== path,
                                ),
                              }))
                            }
                            className="text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                          >
                            ×
                          </button>
                        </span>
                      );
                    })}
                  </div>
                )}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <select
                      aria-label="Lead provider"
                      value={leadProviderOverride}
                      onChange={(e) => updateLeadDraft(() => ({ provider: e.target.value }))}
                      className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-secondary)]"
                    >
                      <option value="">Lead: {activeLeadProvider}</option>
                      {providers
                        .filter((p) => p.enabled)
                        .map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.display_name}
                          </option>
                        ))}
                    </select>
                    <button
                      type="button"
                      onClick={() => void handleAttachImages()}
                      className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
                    >
                      + Image
                    </button>
                    <span className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2 py-0.5 text-ui-10h text-[var(--green)]">
                      Memory: local .md
                    </span>
                  </div>
                  <button
                    type="submit"
                    disabled={sendingLead || !leadInput.trim()}
                    className="inline-flex h-[30px] items-center gap-1.5 rounded-[6px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-40"
                  >
                    {sendingLead && <Spinner />}
                    {sendingLead ? "Thinking..." : "Send ↵"}
                  </button>
                </div>
              </form>

              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                {firstNeedsYou && (
                  <button
                    type="button"
                    onClick={() => onSelectTask(firstNeedsYou.id, true)}
                    className="rounded-[10px] border border-[var(--amber)]/50 bg-[var(--bg-sidebar)] p-3 text-left transition hover:border-[var(--amber)]"
                  >
                    <div className="text-ui-12 font-semibold text-[var(--ink-primary)]">
                      Unblock waiting task
                    </div>
                    <div className="mt-0.5 truncate text-ui-11 text-[var(--ink-muted)]">
                      {firstNeedsYou.title}
                    </div>
                  </button>
                )}
                {firstRunning && (
                  <button
                    type="button"
                    onClick={() => onSelectTask(firstRunning.id, true)}
                    className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-3 text-left transition hover:border-[var(--border-hover)]"
                  >
                    <div className="text-ui-12 font-semibold text-[var(--ink-primary)]">
                      Inspect live subagent
                    </div>
                    <div className="mt-0.5 truncate text-ui-11 text-[var(--ink-muted)]">
                      {firstRunning.title}
                    </div>
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => {
                    onChangeInspectorTab("tasks");
                    if (!inspectorOpen) onToggleInspectorOpen();
                  }}
                  className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-3 text-left transition hover:border-[var(--border-hover)]"
                >
                  <div className="text-ui-12 font-semibold text-[var(--ink-primary)]">
                    Browse {summary.upNextCount + summary.runningCount} tasks
                  </div>
                  <div className="mt-0.5 text-ui-11 text-[var(--ink-muted)]">
                    Open Tasks inspector or create a task
                  </div>
                </button>
              </div>
            </div>
          </div>
        ) : (
          /* Live Conversational Thread */
          <>
            <div
              className="flex-1 overflow-y-auto px-5 py-5"
              aria-label="Project Lead conversation"
            >
              <div className="mx-auto max-w-3xl space-y-4">
                {messages.map((msg) => {
                  if (msg.role === "user") {
                    return (
                      <div key={msg.id} className="flex justify-end">
                        <div className="max-w-[82%] whitespace-pre-wrap rounded-[14px] rounded-br-[4px] bg-[var(--btn-primary-bg)] px-4 py-2.5 text-ui-13 leading-relaxed text-[var(--btn-primary-ink)]">
                          {msg.text}
                        </div>
                      </div>
                    );
                  }
                  if (msg.role === "system") {
                    return (
                      <div
                        key={msg.id}
                        className="kleiber-mono rounded-[8px] border border-[var(--amber)]/40 bg-[var(--bg-sidebar)] px-3 py-1.5 text-ui-11 text-[var(--amber)]"
                      >
                        ↻ {msg.text}
                      </div>
                    );
                  }
                  if (msg.role === "subagent_event") {
                    const linkedTask = msg.task_id
                      ? projectTasks.find((t) => t.id === msg.task_id)
                      : null;
                    return (
                      <div
                        key={msg.id}
                        className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-3.5 py-2.5 text-ui-12"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="kleiber-mono text-ui-10h font-medium text-[var(--blue)]">
                            Subagent update
                            {msg.provider_name
                              ? ` · ${msg.provider_name.split(" (")[0]}`
                              : ""}
                          </span>
                          {linkedTask && (
                            <button
                              type="button"
                              onClick={() => onSelectTask(linkedTask.id, true)}
                              className="text-ui-11 text-[var(--blue)] hover:underline"
                            >
                              Terminal ↗
                            </button>
                          )}
                        </div>
                        <p className="mt-1 whitespace-pre-wrap text-[var(--ink-primary)]">
                          {msg.text}
                        </p>
                      </div>
                    );
                  }
                  return (
                    <div key={msg.id} className="space-y-2.5">
                      <div className="flex items-center gap-2 text-ui-11 text-[var(--ink-muted)]">
                        <span className="inline-flex h-5 w-5 items-center justify-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] text-ui-10 font-semibold text-[var(--ink-primary)]">
                          K
                        </span>
                        <span className="font-medium text-[var(--ink-primary)]">
                          Project Lead
                        </span>
                        {msg.provider_name && (
                          <span className="kleiber-mono">
                            · {msg.provider_name.split(" (")[0]}
                            {msg.model ? ` (${msg.model})` : ""}
                          </span>
                        )}
                      </div>
                      <p className="whitespace-pre-wrap text-ui-13 leading-relaxed text-[var(--ink-primary)]">
                        {msg.text}
                      </p>
                      {msg.spawned_task_ids.length > 0 && (
                        <div className="space-y-2 pt-1">
                          {msg.spawned_task_ids.map((tid) => {
                            const task = projectTasks.find((t) => t.id === tid);
                            if (!task) return null;
                            return (
                              <InlineSubagentCard
                                key={tid}
                                task={task}
                                session={latestSessionFor(tid)}
                                openRequest={openRequestFor(tid)}
                                onOpenTerminal={(id) => onSelectTask(id, true)}
                                onAnswerRequest={onAnswerInputRequest}
                                onMarkDone={onMarkDone}
                              />
                            );
                          })}
                        </div>
                      )}
                    </div>
                  );
                })}
                {sendingLead && (
                  <div className="flex items-center gap-2 text-ui-12 text-[var(--ink-muted)]">
                    <Spinner />
                    <span>Project Lead is planning and dispatching subagents…</span>
                  </div>
                )}
                <div ref={threadEndRef} />
              </div>
            </div>

            {/* Bottom Lead Composer */}
            <div className="shrink-0 px-5 pb-4 pt-2">
              <form
                onSubmit={handleLeadSubmit}
                className="mx-auto flex max-w-3xl flex-col gap-2 rounded-[10px] border border-[var(--border)] bg-[var(--bg-composer)] px-3.5 py-2.5 transition focus-within:border-[var(--border-hover)]"
              >
                <input
                  aria-label="Message Project Lead"
                  value={leadInput}
                  onChange={(e) => updateLeadDraft(() => ({ text: e.target.value }))}
                  placeholder={`Ask ${project.name} Lead to spawn subagents, check status, or decide next step...`}
                  className="w-full bg-transparent text-ui-13 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:outline-none"
                />
                {leadAttachments.length > 0 && (
                  <div className="flex flex-wrap gap-1.5">
                    {leadAttachments.map((path) => (
                      <span
                        key={path}
                        className="kleiber-mono rounded border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10 text-[var(--ink-secondary)]"
                      >
                        {path.split("/").pop()}
                      </span>
                    ))}
                  </div>
                )}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <select
                      aria-label="Lead provider"
                      value={leadProviderOverride}
                      onChange={(e) => updateLeadDraft(() => ({ provider: e.target.value }))}
                      className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-secondary)]"
                    >
                      <option value="">Lead: {activeLeadProvider}</option>
                      {providers
                        .filter((p) => p.enabled)
                        .map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.display_name}
                          </option>
                        ))}
                    </select>
                    <button
                      type="button"
                      onClick={() => void handleAttachImages()}
                      className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
                    >
                      + Image
                    </button>
                    <span className="kleiber-mono text-ui-10 text-[var(--green)]">
                      Subagents start with a fresh context
                    </span>
                  </div>
                  <button
                    type="submit"
                    disabled={sendingLead || !leadInput.trim()}
                    className="inline-flex h-[28px] items-center gap-1.5 rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-40"
                  >
                    {sendingLead && <Spinner />}
                    Send ↵
                  </button>
                </div>
              </form>
            </div>
          </>
        )}
      </main>

      {/* COLLAPSIBLE RIGHT INSPECTOR (Tasks / Live Terminal / Local Markdown Memory) */}
      {inspectorOpen && (
        <aside
          aria-label="Project Inspector"
          className={`flex h-full min-h-0 shrink-0 flex-col border-l border-[var(--border)] bg-[var(--bg-window)] ${inspectorWidthClass}`}
        >
          <div className="flex h-[52px] shrink-0 items-center justify-between gap-2 border-b border-[var(--border)] px-3.5">
            <div
              role="tablist"
              aria-label="Inspector tabs"
              className="inline-flex rounded-[6px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-0.5"
            >
              {(["tasks", "terminal", "memory"] as const).map((tab) => (
                <button
                  key={tab}
                  type="button"
                  role="tab"
                  aria-selected={inspectorTab === tab}
                  onClick={() => onChangeInspectorTab(tab)}
                  className={`rounded-[4px] px-2.5 py-1 text-ui-11 font-medium capitalize transition ${
                    inspectorTab === tab
                      ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                      : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
                  }`}
                >
                  {tab === "tasks"
                    ? `Tasks (${nowRows.length})`
                    : tab === "terminal"
                      ? "Terminal"
                      : "Memory"}
                </button>
              ))}
            </div>

            <div className="flex items-center gap-1">
              {inspectorTab === "terminal" && (
                <button
                  type="button"
                  onClick={() => setWideTerminal((v) => !v)}
                  title={wideTerminal ? "Restore width" : "Expand terminal pane"}
                  className={MINI_BTN}
                >
                  {wideTerminal ? "Narrow" : "Expand"}
                </button>
              )}
              {inspectorTab === "tasks" && (
                <button
                  type="button"
                  onClick={onOpenNewTask}
                  className={MINI_BTN}
                >
                  + Task
                </button>
              )}
            </div>
          </div>

          {inspectorTab === "tasks" && (
            <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
              <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-3.5 py-2 text-ui-11">
                <div className="flex gap-3">
                  <button
                    type="button"
                    onClick={() => setTaskSubTab("active")}
                    className={
                      taskSubTab === "active"
                        ? "font-semibold text-[var(--ink-primary)]"
                        : "text-[var(--ink-muted)]"
                    }
                  >
                    Active ({nowRows.length})
                  </button>
                  <button
                    type="button"
                    onClick={() => setTaskSubTab("done")}
                    className={
                      taskSubTab === "done"
                        ? "font-semibold text-[var(--ink-primary)]"
                        : "text-[var(--ink-muted)]"
                    }
                  >
                    Done ({doneRows.length})
                  </button>
                </div>
                <button
                  type="button"
                  onClick={onOpenWorkspaceDrawer}
                  className="text-ui-11 text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                >
                  Workspace tools
                </button>
              </div>
              <div className="flex-1 space-y-1.5 overflow-y-auto p-3">
                {(taskSubTab === "active" ? nowRows : doneRows).length === 0 ? (
                  <p className="py-8 text-center text-ui-12 text-[var(--ink-muted)]">
                    No tasks here yet. Ask the Project Lead to start one.
                  </p>
                ) : (
                  (taskSubTab === "active" ? nowRows : doneRows).map((row) => (
                    <div key={row.task.id} className="group relative">
                    <button
                      type="button"
                      onClick={() => onSelectTask(row.task.id, true)}
                      onKeyDown={(e) => {
                        if (!e.altKey) return;
                        const step =
                          e.key === "ArrowUp" ? -1 : e.key === "ArrowDown" ? 1 : 0;
                        if (step === 0) return;
                        e.preventDefault();
                        moveTask(row.task.id, step);
                      }}
                      className={`flex w-full flex-col gap-1 rounded-[8px] border px-3 py-2.5 text-left transition ${
                        activeRow?.task.id === row.task.id
                          ? "border-[var(--border-hover)] bg-[var(--bg-active-row)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-sidebar)] hover:border-[var(--border-hover)]"
                      }`}
                    >
                      <span className="line-clamp-2 text-ui-12 font-medium text-[var(--ink-primary)]">
                        {row.task.title}
                      </span>
                      <div className="flex items-center justify-between gap-2 text-ui-10h">
                        <span
                          className={
                            row.tone === "error"
                              ? "text-[var(--red)]"
                              : row.tone === "blocked"
                                ? "text-[var(--amber)]"
                                : row.tone === "running"
                                  ? "text-[var(--blue)]"
                                  : row.tone === "verified"
                                    ? "text-[var(--green)]"
                                    : "text-[var(--ink-muted)]"
                          }
                        >
                          ● {row.statusLabel}
                        </span>
                        <span className="kleiber-mono text-[var(--ink-muted)]">
                          {row.modelTag}
                        </span>
                      </div>
                    </button>
                    {(groupPosition(projectTasks, row.task.id)?.size ?? 0) > 1 && (
                      <span className="absolute right-2 top-2 hidden gap-0.5 group-focus-within:inline-flex group-hover:inline-flex">
                        {([-1, 1] as const).map((step) => (
                          <button
                            key={step}
                            type="button"
                            aria-label={`Move ${row.task.title} ${step < 0 ? "up" : "down"}`}
                            onClick={() => moveTask(row.task.id, step)}
                            className="rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-1.5 text-ui-10 text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                          >
                            {step < 0 ? "↑" : "↓"}
                          </button>
                        ))}
                      </span>
                    )}
                    </div>
                  ))
                )}
              </div>
            </div>
          )}

          {inspectorTab === "terminal" && (
            <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
              <div className="flex shrink-0 items-center justify-between gap-2 border-b border-[var(--border-subtle)] px-3.5 py-1.5 text-ui-11 text-[var(--ink-muted)]">
                Next launch runs as
                <RhythmSwitch rhythm={rhythm} onChange={onChangeRhythm} />
              </div>
              <div className="min-h-0 flex-1 overflow-hidden">
                <ConductorStage
                  row={activeRow}
                  launchPlan={launchPlan}
                  planError={planError}
                  onRetryPlan={onRetryPlan}
                  viewingEarlierSession={viewingEarlierSession}
                  onShowLatestSession={onShowLatestSession}
                  providers={providers}
                  preferredTerminal={preferredTerminal}
                  effectiveTheme={effectiveTheme}
                  rhythm={rhythm}
                  providerOverride={providerOverride}
                  capabilitiesText={capabilitiesText}
                  launching={launching}
                  busyKey={busyKey}
                  busyLabel={busyLabel}
                  sessionLogs={sessionLogs}
                  liveSessionTabs={liveSessionTabs}
                  sharedWorkspaceNotice={sharedWorkspaceNotice}
                  waitingForInputReason={waitingForInputReason}
                  lastVerification={lastVerification}
                  openInputRequest={
                    activeRow ? openRequestFor(activeRow.task.id) : null
                  }
                  onAnswerInputRequest={onAnswerInputRequest}
                  onSelectLiveTab={onSelectLiveTab}
                  onChangeProviderOverride={onChangeProviderOverride}
                  onChangeCapabilities={onChangeCapabilities}
                  onLaunchSession={onLaunchSession}
                  onResumeSession={onResumeSession}
                  onUnblockTask={onUnblockTask}
                  onBlockTask={onBlockTask}
                  onMarkDone={onMarkDone}
                  onVerifyGate={onVerifyGate}
                  onFailoverSession={onFailoverSession}
                  onOpenTmuxTerminal={onOpenTmuxTerminal}
                  onPtyAttach={onPtyAttach}
                  onPtyWrite={onPtyWrite}
                  onPtyResize={onPtyResize}
                  onPtyDetach={onPtyDetach}
                  onOpenUrl={onOpenUrl}
                  onCopyText={onCopyText}
                  onPtySubscribeData={onPtySubscribeData}
                  onPtySubscribeExit={onPtySubscribeExit}
                  onSubscribeFileDrop={onSubscribeFileDrop}
                  onLoadAttachmentPreview={onLoadAttachmentPreview}
                  onRemoveAttachment={onRemoveAttachment}
                  onDeleteTask={onDeleteTask}
                  onOpenWorkspaceMemory={() => onChangeInspectorTab("memory")}
                />
              </div>
              {activeRow && (
                <form
                  onSubmit={handleReportSubmit}
                  className="flex shrink-0 items-center gap-1.5 border-t border-[var(--border)] bg-[var(--bg-sidebar)] px-3 py-2"
                >
                  <input
                    aria-label="Report subagent note to Project Lead"
                    value={reportText}
                    onChange={(e) => setReportText(e.target.value)}
                    placeholder="Post an update from this subagent to the Lead thread..."
                    className="min-w-0 flex-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-11 text-[var(--ink-primary)]"
                  />
                  <button
                    type="submit"
                    disabled={!reportText.trim()}
                    className={MINI_BTN}
                  >
                    Sync to Lead
                  </button>
                </form>
              )}
            </div>
          )}

          {inspectorTab === "memory" && (
            <div className="flex-1 space-y-4 overflow-y-auto p-4 text-ui-12">
              <p className="text-ui-11h text-[var(--ink-body)]">
                All project memory lives in local Markdown files — never locked
                to Claude, Antigravity, or Codex. Lead failover reads these
                files directly.
              </p>

              <div className="space-y-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-3">
                <div className="flex items-center justify-between">
                  <span className="kleiber-mono text-ui-11 font-semibold text-[var(--ink-primary)]">
                    MEMORY.md
                  </span>
                  <div className="flex gap-1.5">
                    <button
                      type="button"
                      onClick={() => void onBootstrapMemory(project.id)}
                      className={MINI_BTN}
                    >
                      Auto-fill
                    </button>
                    <button
                      type="button"
                      onClick={() => void onSaveMemory(project.id, memoryDraft)}
                      className={MINI_BTN}
                    >
                      Save
                    </button>
                  </div>
                </div>
                <textarea
                  aria-label="MEMORY.md editor"
                  rows={8}
                  value={memoryDraft}
                  onChange={(e) => setMemoryDraft(e.target.value)}
                  className="kleiber-mono w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] p-2 text-ui-11 text-[var(--ink-secondary)]"
                />
              </div>

              <div className="space-y-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-3">
                <div className="flex items-center justify-between">
                  <span className="kleiber-mono text-ui-11 font-semibold text-[var(--ink-primary)]">
                    lead-thread.md
                  </span>
                  <button
                    type="button"
                    onClick={() => void onSaveLeadThread(threadDraft)}
                    className={MINI_BTN}
                  >
                    Save thread
                  </button>
                </div>
                <textarea
                  aria-label="lead-thread.md editor"
                  rows={8}
                  value={threadDraft}
                  onChange={(e) => setThreadDraft(e.target.value)}
                  className="kleiber-mono w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] p-2 text-ui-11 text-[var(--ink-secondary)]"
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-3">
                <span className="text-ui-11 text-[var(--ink-body)]">
                  Phase:{" "}
                  <strong className="text-[var(--ink-primary)]">
                    {project.phase}
                  </strong>
                </span>
                <div className="flex gap-1.5">
                  <button
                    type="button"
                    onClick={() =>
                      void onChangePhase(
                        project.id,
                        project.phase === "prioritized"
                          ? "active"
                          : "prioritized",
                      )
                    }
                    className={MINI_BTN}
                  >
                    {project.phase === "prioritized" ? "Unpin" : "Pin to Focus"}
                  </button>
                  <button
                    type="button"
                    onClick={onOpenWorkspaceDrawer}
                    className={MINI_BTN}
                  >
                    Import / Skills
                  </button>
                </div>
              </div>
            </div>
          )}
        </aside>
      )}
    </div>
  );
}
