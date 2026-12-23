import { describeCompletion } from "../domain/portfolio";
import { useEffect, useMemo, useState, type FormEvent } from "react";
import type { FileDropEvent } from "../domain/terminalDrop";
import {
  describeSessionWorktree,
  type LiveSessionTab,
  type SharedWorkspaceNotice,
  type TaskRowPresentation,
  describeMcpSelection,
} from "../domain/conductorStage";
import type { InputRequest } from "../domain/godMode";
import type { ProviderProfile } from "../domain/health";
import {
  canResumeSession,
  gateVerdictLabel,
  type ExecutionMode,
  type LaunchPlan,
  type SessionLogEntry,
  type VerificationOutcome,
} from "../domain/session";
import {
  formatTokenUsage,
  parseSessionLogEntries,
  stripAnsi,
} from "../domain/sessionLogs";
import type { PreferredTerminal } from "../domain/settings";
import { EmbeddedTerminal } from "./EmbeddedTerminal";
import { Spinner, type BusyActionKey } from "./Spinner";
import { TaskAttachmentsStrip } from "./TaskAttachmentsStrip";

const EXTERNAL_TERMINAL_LABEL: Record<PreferredTerminal, string> = {
  auto: "Open External",
  iterm: "Open in iTerm",
  terminal: "Open in Terminal",
  ghostty: "Open in Ghostty",
  warp: "Open in Warp",
};

interface ConductorStageProps {
  row: TaskRowPresentation | null;
  launchPlan: LaunchPlan | null;
  /** Why the launch could not be prepared, if it failed. */
  planError?: string | null;
  onRetryPlan?: () => void;
  /** The session shown is an earlier one the operator picked, not the latest. */
  viewingEarlierSession?: boolean;
  onShowLatestSession?: () => void;
  providers: ProviderProfile[];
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
  openInputRequest?: InputRequest | null;
  onAnswerInputRequest?: (requestId: string, answer: string) => Promise<void>;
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
  onPtyAttach: (
    tmuxSession: string,
    cols: number,
    rows: number,
  ) => Promise<void>;
  onPtyWrite: (tmuxSession: string, data: string) => Promise<void>;
  onPtyResize: (
    tmuxSession: string,
    cols: number,
    rows: number,
  ) => Promise<void>;
  onPtyDetach: (tmuxSession: string) => Promise<void>;
  onOpenUrl: (url: string) => Promise<void>;
  onCopyText: (text: string) => Promise<void>;
  onPtySubscribeData: (
    handler: (session: string, data: string) => void,
  ) => Promise<() => void>;
  onPtySubscribeExit: (
    handler: (session: string) => void,
  ) => Promise<() => void>;
  onSubscribeFileDrop: (
    handler: (event: FileDropEvent) => void,
  ) => Promise<() => void>;
  onOpenWorkspaceMemory: () => void;
  onLoadAttachmentPreview: (
    taskId: string,
    storedPath: string,
  ) => Promise<string>;
  onRemoveAttachment: (taskId: string, storedPath: string) => Promise<void>;
  onDeleteTask: (taskId: string) => Promise<void>;
}

export function ConductorStage({
  row,
  launchPlan,
  planError = null,
  onRetryPlan,
  viewingEarlierSession = false,
  onShowLatestSession,
  providers,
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
  openInputRequest,
  onAnswerInputRequest,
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
  onOpenWorkspaceMemory,
  onLoadAttachmentPreview,
  onRemoveAttachment,
  onDeleteTask,
}: ConductorStageProps) {
  const [composerText, setComposerText] = useState("");
  const [showMcpInput, setShowMcpInput] = useState(false);
  const [pauseMode, setPauseMode] = useState(false);
  const [specExpanded, setSpecExpanded] = useState(false);
  const [showCommandPreview, setShowCommandPreview] = useState(false);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [showRawLogs, setShowRawLogs] = useState(false);
  const [blockerReply, setBlockerReply] = useState("");

  const currentTaskId = row?.task.id ?? null;
  useEffect(() => {
    setSpecExpanded(false);
    setShowCommandPreview(false);
    setPauseMode(false);
    setConfirmingDelete(false);
    setShowRawLogs(false);
    setBlockerReply("");
  }, [currentTaskId]);

  const parsedLogs = useMemo(
    () => parseSessionLogEntries(sessionLogs),
    [sessionLogs],
  );
  const usagePill = useMemo(
    () => formatTokenUsage(parsedLogs.usage),
    [parsedLogs.usage],
  );

  if (!row) {
    return (
      <main className="flex h-full min-h-0 min-w-0 flex-col items-center justify-center overflow-hidden bg-[var(--bg-stage)] p-8 text-center">
        <p className="text-ui-14 font-medium text-[var(--ink-secondary)]">
          Select a task from the queue to inspect its Fresh Context Pack.
        </p>
        <p className="mt-1.5 text-ui-12 text-[var(--ink-muted)]">
          Press{" "}
          <kbd className="kleiber-mono rounded bg-[var(--bg-btn)] px-1.5 py-0.5 text-[var(--ink-primary)]">
            ⌘K
          </kbd>{" "}
          anytime to jump across workspaces or open Settings.
        </p>
      </main>
    );
  }

  const { task, projectName, latestSession } = row;
  const activeVerification =
    lastVerification && latestSession?.id === lastVerification.session_id
      ? lastVerification
      : null;

  const completion = task.status === "done" ? describeCompletion(task) : null;
  const gatePillText = activeVerification
    ? `.gate · ${gateVerdictLabel(activeVerification.evaluation.verdict).toLowerCase()}`
    : completion
      ? completion.gateLabel
      : latestSession?.status === "failed"
        ? ".gate · failing"
        : task.verification_command
          ? ".gate · ready"
          : ".gate · pending";

  const gatePassed =
    activeVerification?.evaluation.verdict === "passed" ||
    completion?.gatePassed === true;

  const isLongSpec = task.description.length > 180;
  const hasRunningSession = latestSession?.status === "running";
  const hasInteractivePty = Boolean(
    hasRunningSession && latestSession?.tmux_session,
  );
  const canResume = canResumeSession(latestSession, task.status, rhythm);
  const worktreeSummary = describeSessionWorktree(latestSession);
  const isBusy = launching || busyKey !== null;
  const plannedMcp = launchPlan
    ? describeMcpSelection(
        launchPlan.recommendation.provider_kind,
        launchPlan.mcp_selection.selected_servers,
      )
    : null;

  async function handleBlockerReplySubmit(event: FormEvent) {
    event.preventDefault();
    if (isBusy || !openInputRequest || !onAnswerInputRequest) return;
    const answer = blockerReply.trim();
    if (!answer) return;
    await onAnswerInputRequest(openInputRequest.id, answer);
    setBlockerReply("");
  }

  async function handleComposerSubmit(event: FormEvent) {
    event.preventDefault();
    if (isBusy) return;
    const val = composerText.trim();
    if (!val) return;
    if (pauseMode) {
      await onBlockTask(task.id, val);
      setPauseMode(false);
    } else {
      await onLaunchSession(val);
    }
    setComposerText("");
  }

  return (
    <main className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden bg-[var(--bg-stage)]">
      <header className="flex h-[52px] shrink-0 items-center justify-between gap-3 border-b border-[var(--border)] px-6">
        <div className="flex min-w-0 items-center gap-2 text-ui-13 font-medium text-[var(--ink-body)]">
          <span className="shrink-0">{projectName}</span>
          <span>/</span>
          <strong className="truncate font-semibold text-[var(--ink-primary)]">
            {task.title}
          </strong>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {viewingEarlierSession ? (
            <>
              <span className="text-ui-12 text-[var(--ink-muted)]">
                Earlier session
              </span>
              <button
                type="button"
                onClick={onShowLatestSession}
                className="inline-flex h-[30px] items-center rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)]"
              >
                Back to latest
              </button>
            </>
          ) : hasRunningSession && latestSession ? (
            <>
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onVerifyGate(latestSession.id)}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
              >
                {busyKey === "gate" && <Spinner />}
                {busyKey === "gate" ? "Running .gate..." : "Run .gate"}
              </button>
              {task.status !== "done" && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => onMarkDone(task.id)}
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {busyKey === "done" && <Spinner />}
                  {busyKey === "done" ? "Closing..." : "Mark Done"}
                </button>
              )}
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onFailoverSession(latestSession.id)}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--amber)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
              >
                {busyKey === "failover" && <Spinner />}
                {busyKey === "failover" ? "Failing over..." : "Failover"}
              </button>
              {latestSession.tmux_session && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() =>
                    onOpenTmuxTerminal(latestSession.tmux_session!)
                  }
                  className="inline-flex h-[30px] items-center rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {EXTERNAL_TERMINAL_LABEL[preferredTerminal]}
                </button>
              )}
            </>
          ) : (
            <>
              {latestSession && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => onVerifyGate(latestSession.id)}
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {busyKey === "gate" && <Spinner />}
                  {busyKey === "gate" ? "Running .gate..." : "Run .gate"}
                </button>
              )}
              {task.status !== "done" && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => onMarkDone(task.id)}
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {busyKey === "done" && <Spinner />}
                  {busyKey === "done" ? "Closing..." : "Mark Done"}
                </button>
              )}
              {canResume && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => {
                    const note = composerText.trim() || undefined;
                    setComposerText("");
                    void onResumeSession(note);
                  }}
                  title={
                    worktreeSummary
                      ? `Continue the previous CLI conversation inside isolated worktree ${worktreeSummary.branch}`
                      : "Continue the previous conversation with the agent CLI (--continue)"
                  }
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {busyKey === "resume" && <Spinner />}
                  {busyKey === "resume" ? "Resuming..." : "Resume"}
                </button>
              )}
              <button
                type="button"
                disabled={isBusy || task.status === "done"}
                onClick={() => void onLaunchSession()}
                title={
                  canResume
                    ? "Start a brand-new 0-history session instead of resuming"
                    : undefined
                }
                className={
                  canResume
                    ? "inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-40"
                    : "inline-flex h-[30px] items-center gap-1.5 rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-40"
                }
              >
                {(launching || busyKey === "launch") && <Spinner />}
                {launching || busyKey === "launch"
                  ? "Starting..."
                  : rhythm === "conductor"
                    ? "Start Agent"
                    : "Run Autonomous"}
              </button>
            </>
          )}
        </div>
      </header>

      <div className="flex flex-1 min-h-0 flex-col gap-3 overflow-hidden px-6 py-4">
        <div className="flex shrink-0 flex-wrap items-center gap-2">
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-11 text-[var(--ink-body)]">
            0 chat history
          </span>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-11 text-[var(--ink-body)]">
            AGENTS.md
          </span>
          <button
            type="button"
            onClick={onOpenWorkspaceMemory}
            className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-11 text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)]"
          >
            MEMORY.md
            {launchPlan
              ? ` · ${launchPlan.context_pack.l0_memory_lines} lines`
              : ""}
          </button>
          <span
            title={
              plannedMcp?.detail ?? "Known once a launch is prepared"
            }
            className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-11 text-[var(--green)]"
          >
            {launchPlan && plannedMcp
              ? launchPlan.recommendation.provider_kind === "agy_cli"
                ? plannedMcp.label
                : `${plannedMcp.label} (-${Math.round(launchPlan.mcp_selection.estimated_tokens_saved / 1000)}k tok)`
              : "MCP: no plan yet"}
          </span>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-11 text-[var(--ink-body)]">
            {launchPlan?.rtk_enabled ? "rtk on" : "rtk off"}
          </span>
          {worktreeSummary && (
            <span
              data-testid="worktree-badge"
              title={`Isolated git worktree at ${worktreeSummary.path}. Click Resume to continue inside this branch.`}
              className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--blue)]/40 bg-[var(--bg-window)] px-2.5 py-1 text-ui-11 text-[var(--blue)]"
            >
              worktree · {worktreeSummary.branch}
            </span>
          )}
        </div>

        {task.status === "awaiting_decision" && (
          <div className="flex shrink-0 flex-col gap-2 rounded-[10px] border border-[var(--border)] border-l-2 border-l-[var(--amber)] bg-[var(--bg-card)] px-4 py-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-ui-11h font-semibold text-[var(--amber)]">
                Decision Required (Paused)
              </span>
              <span className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-1.5 py-0.5 text-ui-9h text-[var(--ink-body)]">
                {row.modelTag}
              </span>
            </div>
            <p className="whitespace-pre-wrap text-ui-12h leading-[1.45] text-[var(--ink-primary)]">
              {stripAnsi(
                openInputRequest?.question ??
                  task.blocked_by ??
                  "Human decision required before resuming.",
              )}
            </p>
            {openInputRequest && onAnswerInputRequest && (
              <form
                onSubmit={handleBlockerReplySubmit}
                className="flex items-center gap-2"
              >
                <input
                  aria-label="Reply to blocker"
                  value={blockerReply}
                  onChange={(e) => setBlockerReply(e.target.value)}
                  placeholder={
                    hasInteractivePty
                      ? "Reply directly to the live terminal"
                      : "Your answer; re-queues the task with it"
                  }
                  className="min-w-0 flex-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-primary)]"
                />
                <button
                  type="submit"
                  disabled={isBusy || !blockerReply.trim()}
                  className="inline-flex h-[28px] shrink-0 items-center rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-40"
                >
                  {hasInteractivePty ? "Answer & Send" : "Answer & Re-queue"}
                </button>
              </form>
            )}
            <div className="flex flex-wrap items-center gap-2.5">
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onUnblockTask(task.id)}
                className={
                  openInputRequest && onAnswerInputRequest
                    ? "inline-flex h-[28px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                    : "inline-flex h-[28px] items-center gap-1.5 rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                }
              >
                {busyKey === "unblock" && <Spinner />}
                Unblock &amp; Ready
              </button>
              <span className="text-ui-11 text-[var(--ink-muted)]">
                Marks task Ready without launching an agent yet.
              </span>
            </div>
          </div>
        )}

        {task.description && (
          <div className="shrink-0 rounded-[10px] border border-[var(--border)] bg-[var(--bg-card)] px-4 py-2.5 text-ui-12 leading-relaxed text-[var(--ink-secondary)]">
            <p
              className={
                specExpanded || !isLongSpec
                  ? "max-h-36 overflow-y-auto whitespace-pre-wrap"
                  : "line-clamp-2 whitespace-pre-wrap"
              }
            >
              {task.description}
            </p>
            {(task.depends_on.length > 0 || isLongSpec) && (
              <div className="mt-1.5 flex flex-wrap items-center justify-between gap-2 text-ui-11 text-[var(--ink-muted)]">
                <div className="flex flex-wrap gap-3">
                  {task.depends_on.length > 0 && (
                    <span>Depends on: {task.depends_on.join(", ")}</span>
                  )}
                </div>
                {isLongSpec && (
                  <button
                    type="button"
                    onClick={() => setSpecExpanded((v) => !v)}
                    className="font-medium text-[var(--ink-primary)] hover:underline"
                  >
                    {specExpanded ? "Hide full spec" : "Show full spec"}
                  </button>
                )}
              </div>
            )}
          </div>
        )}

        {!hasRunningSession && (
          <div className="flex shrink-0 flex-wrap items-center gap-2">
            {confirmingDelete ? (
              <>
                <span className="text-ui-11 text-[var(--ink-secondary)]">
                  Delete this task
                  {(task.attachments ?? []).length > 0 ? " and its images" : ""}
                  ? This cannot be undone.
                </span>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={async () => {
                    await onDeleteTask(task.id);
                    setConfirmingDelete(false);
                  }}
                  className="h-[26px] rounded-[5px] border border-[var(--red)]/50 bg-[var(--bg-btn)] px-2.5 text-ui-11 font-medium text-[var(--red)] disabled:opacity-50"
                >
                  Confirm delete
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmingDelete(false)}
                  className="h-[26px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 text-ui-11 text-[var(--ink-secondary)]"
                >
                  Keep task
                </button>
              </>
            ) : (
              <button
                type="button"
                disabled={isBusy}
                onClick={() => setConfirmingDelete(true)}
                className="h-[26px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 text-ui-11 text-[var(--ink-muted)] hover:text-[var(--red)] disabled:opacity-50"
              >
                Delete task
              </button>
            )}
          </div>
        )}

        <TaskAttachmentsStrip
          taskId={task.id}
          attachments={task.attachments ?? []}
          disabled={isBusy}
          onLoadPreview={onLoadAttachmentPreview}
          onRemove={onRemoveAttachment}
        />

        {!hasRunningSession && sharedWorkspaceNotice && (
          <div
            role="note"
            data-testid="shared-working-tree-notice"
            className="flex shrink-0 items-start gap-2 rounded-[8px] border border-[var(--amber)]/40 bg-[var(--bg-card)] px-3.5 py-2 text-ui-11h text-[var(--amber)]"
          >
            <span className="mt-[5px] h-[6px] w-[6px] shrink-0 rounded-full bg-[var(--amber)]" />
            <span className="leading-snug">{sharedWorkspaceNotice.message}</span>
          </div>
        )}

        <div className="flex flex-1 min-h-0 flex-col overflow-hidden rounded-[10px] border border-[var(--border)] bg-[var(--bg-window)]">
          {liveSessionTabs.length > 0 && (
            <div
              role="tablist"
              aria-label="Live terminal sessions"
              className="flex shrink-0 items-center gap-1 overflow-x-auto border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-2.5 py-1.5"
            >
              {liveSessionTabs.map((tab) => {
                const isActive =
                  latestSession?.id === tab.sessionId ||
                  (hasInteractivePty &&
                    latestSession?.tmux_session === tab.tmuxSession);
                const dotClass =
                  tab.state === "needs_input"
                    ? "bg-[var(--amber)] animate-pulse"
                    : tab.state === "exited"
                      ? "bg-[var(--ink-ghost)]"
                      : "bg-[var(--blue)]";
                return (
                  <button
                    key={tab.sessionId}
                    type="button"
                    role="tab"
                    aria-selected={isActive}
                    data-tab-state={tab.state}
                    title={
                      tab.waitingReason
                        ? `${tab.taskTitle} · ${tab.providerLabel} (${tab.model}) — ${tab.waitingReason}`
                        : `${tab.taskTitle} · ${tab.providerLabel} (${tab.model})`
                    }
                    onClick={() => onSelectLiveTab(tab)}
                    className={`inline-flex max-w-[280px] shrink-0 items-center gap-1.5 rounded-[5px] border px-2.5 py-1 text-left transition ${
                      isActive
                        ? "border-[var(--border-hover)] bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                        : "border-transparent bg-transparent text-[var(--ink-secondary)] hover:border-[var(--border)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <span
                      className={`h-[6px] w-[6px] shrink-0 rounded-full ${dotClass}`}
                    />
                    <span className="truncate text-ui-11 font-medium">
                      {tab.taskTitle}
                    </span>
                    <span className="kleiber-mono shrink-0 text-ui-10 text-[var(--ink-muted)]">
                      {tab.providerLabel} · {tab.model}
                    </span>
                    {tab.state === "needs_input" && (
                      <span className="kleiber-mono shrink-0 rounded-[3px] border border-[var(--amber)]/40 bg-[var(--bg-btn)] px-1 text-ui-9h font-medium text-[var(--amber)]">
                        Input
                      </span>
                    )}
                    {tab.state === "exited" && (
                      <span className="kleiber-mono shrink-0 rounded-[3px] border border-[var(--border)] bg-[var(--bg-btn)] px-1 text-ui-9h text-[var(--ink-muted)]">
                        Exited
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          )}

          <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-3.5 py-2">
            <span className="kleiber-mono text-ui-11 text-[var(--ink-body)]">
              {hasInteractivePty && latestSession
                ? `Live PTY · ${latestSession.provider_name.split(" (")[0]} (${latestSession.model})`
                : latestSession
                  ? `Last session (${latestSession.status}) · ${latestSession.model}`
                  : launchPlan
                    ? `Ready · ${launchPlan.recommendation.provider_name.split(" (")[0]} (${launchPlan.recommendation.model})`
                    : "Agent Session"}
            </span>
            <div className="flex items-center gap-2">
              {waitingForInputReason && (
                <span className="kleiber-mono inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--amber)]/40 bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h font-medium text-[var(--amber)]">
                  <span className="h-[6px] w-[6px] animate-pulse rounded-full bg-[var(--amber)]" />
                  Input needed · {waitingForInputReason}
                </span>
              )}
              {!hasInteractivePty && usagePill && (
                <span className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-window)] px-2 py-0.5 text-ui-10 text-[var(--ink-muted)]">
                  {usagePill}
                </span>
              )}
              {!hasInteractivePty && parsedLogs.hasStructuredEvents && (
                <button
                  type="button"
                  onClick={() => setShowRawLogs((v) => !v)}
                  className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10 text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                >
                  {showRawLogs ? "Formatted" : "Raw JSON"}
                </button>
              )}
              {!hasInteractivePty && !viewingEarlierSession && launchPlan && (
                <button
                  type="button"
                  onClick={() => setShowCommandPreview((v) => !v)}
                  className="kleiber-mono text-ui-10h text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                >
                  {showCommandPreview ? "Hide command" : "Command preview"}
                </button>
              )}
              <span
                className={`kleiber-mono rounded-[4px] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h ${
                  gatePassed ? "text-[var(--green)]" : "text-[var(--amber)]"
                }`}
              >
                {gatePillText}
              </span>
            </div>
          </div>

          {busyLabel && (
            <div className="kleiber-mono flex shrink-0 items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-emblem)] px-3.5 py-2 text-ui-11 text-[var(--blue)]">
              <Spinner />
              <span>{busyLabel}</span>
            </div>
          )}

          {activeVerification && (
            <div className="kleiber-mono shrink-0 border-b border-[var(--border-subtle)] bg-[var(--bg-emblem)] px-3.5 py-2 text-ui-11">
              <p
                className={
                  activeVerification.evaluation.verdict === "passed"
                    ? "text-[var(--green)]"
                    : "text-[var(--amber)]"
                }
              >
                $ {activeVerification.evaluation.command ?? "sh .gate"} →{" "}
                {gateVerdictLabel(activeVerification.evaluation.verdict)}
              </p>
              <p className="mt-0.5 text-[var(--ink-secondary)]">
                {activeVerification.evaluation.tail_output}
              </p>
            </div>
          )}

          {hasInteractivePty ? (
            <EmbeddedTerminal
              key={latestSession!.tmux_session!}
              tmuxSession={latestSession!.tmux_session!}
              effectiveTheme={effectiveTheme}
              onAttach={onPtyAttach}
              onWrite={onPtyWrite}
              onResize={onPtyResize}
              onDetach={onPtyDetach}
              onOpenUrl={onOpenUrl}
              onCopyText={onCopyText}
              onSubscribeData={onPtySubscribeData}
              onSubscribeExit={onPtySubscribeExit}
              onSubscribeFileDrop={onSubscribeFileDrop}
            />
          ) : (
            <div className="flex-1 min-h-0 overflow-y-auto px-4 py-3.5 text-ui-11h leading-[1.65] text-[var(--ink-body)]">
              {showCommandPreview && launchPlan && (
                <div className="kleiber-mono mb-3 whitespace-pre-wrap break-words rounded border border-[var(--border)] bg-[var(--bg-sidebar)] p-2.5 text-ui-11 text-[var(--ink-secondary)]">
                  $ {launchPlan.command_preview}
                </div>
              )}
              {planError && !viewingEarlierSession && (
                <div
                  role="alert"
                  className="mb-3 flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--red)] px-3 py-2 text-ui-12 text-[var(--red)]"
                >
                  <span>Could not prepare a launch: {planError}</span>
                  {onRetryPlan && (
                    <button
                      type="button"
                      onClick={onRetryPlan}
                      className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-ui-11 text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                    >
                      Retry
                    </button>
                  )}
                </div>
              )}
              {latestSession ? (
                <>
                  <div className="kleiber-mono mb-2 text-[var(--blue)]">
                    [{latestSession.provider_name}]{" "}
                    {stripAnsi(latestSession.output_summary)}
                  </div>
                  {worktreeSummary && canResume && (
                    <div className="mb-3 rounded-[6px] border border-[var(--blue)]/30 bg-[var(--bg-sidebar)] px-3 py-2 text-ui-11h text-[var(--ink-secondary)]">
                      Changes from this session live in isolated worktree{" "}
                      <code className="kleiber-mono text-[var(--blue)]">
                        {worktreeSummary.branch}
                      </code>
                      . Click <strong>Resume</strong> above to continue there,
                      or <strong>Start Agent</strong> for a fresh session.
                    </div>
                  )}
                  {parsedLogs.hasStructuredEvents && !showRawLogs ? (
                    <div className="space-y-2.5">
                      {parsedLogs.items.map((item, idx) => {
                        if (item.kind === "message") {
                          return (
                            <div
                              key={`msg-${item.timestamp}-${idx}`}
                              className="whitespace-pre-wrap rounded-[6px] border border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-3 py-2 text-ui-12 leading-relaxed text-[var(--ink-primary)]"
                            >
                              {item.text}
                            </div>
                          );
                        }
                        if (item.kind === "command") {
                          return (
                            <details
                              key={`cmd-${item.timestamp}-${idx}`}
                              className="kleiber-mono rounded-[6px] border border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-3 py-1.5 text-ui-11"
                            >
                              <summary className="cursor-pointer select-none text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]">
                                Ran {item.label}
                                {item.exitCode !== null && (
                                  <span
                                    className={
                                      item.exitCode === 0
                                        ? " ml-2 text-[var(--green)]"
                                        : " ml-2 text-[var(--amber)]"
                                    }
                                  >
                                    · exit {item.exitCode}
                                  </span>
                                )}
                              </summary>
                              {item.output && (
                                <pre className="mt-1.5 max-h-48 overflow-auto whitespace-pre-wrap border-t border-[var(--border-subtle)] pt-1.5 text-ui-10h text-[var(--ink-muted)]">
                                  {item.output}
                                </pre>
                              )}
                            </details>
                          );
                        }
                        return (
                          <div
                            key={`sys-${item.timestamp}-${idx}`}
                            className="kleiber-mono whitespace-pre-wrap text-ui-11 text-[var(--ink-muted)]"
                          >
                            <span className="text-[var(--amber)]">
                              [{item.stream}]
                            </span>{" "}
                            {item.text}
                          </div>
                        );
                      })}
                    </div>
                  ) : (
                    <div className="kleiber-mono whitespace-pre-wrap">
                      {sessionLogs.map((entry, idx) => (
                        <div key={`${entry.timestamp_unix}-${idx}`}>
                          <span className="text-[var(--amber)]">
                            [{entry.stream}]
                          </span>{" "}
                          {stripAnsi(entry.message)}
                        </div>
                      ))}
                    </div>
                  )}
                </>
              ) : launchPlan ? (
                <div className="space-y-1.5">
                  <p className="font-sans text-ui-12h text-[var(--ink-primary)]">
                    Click <strong>Start Agent</strong> to open a live embedded
                    terminal on{" "}
                    <strong>{launchPlan.recommendation.provider_name}</strong>{" "}
                    (<code>{launchPlan.recommendation.model}</code>).
                  </p>
                  <p className="font-sans text-ui-12 text-[var(--ink-muted)]">
                    Context Pack: ~{launchPlan.context_pack.estimated_tokens}{" "}
                    tokens · {launchPlan.recommendation.reason}
                  </p>
                </div>
              ) : planError ? null : (
                <p className="font-sans text-ui-12 text-[var(--ink-muted)]">
                  Preparing Fresh Context Pack...
                </p>
              )}
            </div>
          )}
        </div>
      </div>

      {!hasInteractivePty && !viewingEarlierSession && (
        <div className="shrink-0 px-6 pb-4">
          <form
            onSubmit={handleComposerSubmit}
            className="flex flex-col gap-2.5 rounded-[6px] border border-[var(--border)] bg-[var(--bg-composer)] px-3.5 pb-2.5 pt-3 transition focus-within:border-[var(--border-hover)]"
          >
            <input
              type="text"
              aria-label="Guide Conductor"
              placeholder={
                pauseMode
                  ? "Write why this task is paused for a human decision..."
                  : "Send an instruction to start the agent immediately..."
              }
              value={composerText}
              onChange={(e) => setComposerText(e.target.value)}
              className="w-full bg-transparent text-ui-13 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:outline-none"
            />

            {showMcpInput && (
              <input
                type="text"
                aria-label="Required MCP capabilities"
                placeholder="Optional MCP capabilities (e.g. design, browser)..."
                value={capabilitiesText}
                onChange={(e) => onChangeCapabilities(e.target.value)}
                className="kleiber-mono w-full rounded border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-1 text-ui-11 text-[var(--ink-secondary)] placeholder-[var(--ink-ghost)] focus:outline-none"
              />
            )}

            <div className="flex items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <select
                  aria-label="Provider override"
                  value={providerOverride}
                  onChange={(e) => onChangeProviderOverride(e.target.value)}
                  className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-secondary)] focus:outline-none"
                >
                  <option value="">
                    Auto:{" "}
                    {launchPlan?.recommendation.provider_name.split(" (")[0] ??
                      "Smart Router"}{" "}
                    · {launchPlan?.recommendation.model ?? row.task.complexity}
                  </option>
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
                  onClick={() => setShowMcpInput((v) => !v)}
                  className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
                >
                  {capabilitiesText.trim()
                    ? `MCP: ${capabilitiesText}`
                    : (plannedMcp?.label ?? "MCP tools")}
                </button>

                <button
                  type="button"
                  onClick={() => setPauseMode((v) => !v)}
                  className={`kleiber-mono rounded-[4px] border px-2 py-0.5 text-ui-10h transition ${
                    pauseMode
                      ? "border-[var(--amber)]/50 bg-[var(--bg-btn)] text-[var(--amber)]"
                      : "border-[var(--border)] bg-[var(--bg-btn)] text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                  }`}
                >
                  {pauseMode ? "Mode: Pause" : "Pause / Block"}
                </button>
              </div>

              <button
                type="submit"
                disabled={isBusy}
                aria-label="Send to Conductor"
                className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] text-ui-12 text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)] disabled:cursor-not-allowed disabled:opacity-50"
              >
                →
              </button>
            </div>
          </form>
        </div>
      )}
    </main>
  );
}
