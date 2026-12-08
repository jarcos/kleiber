import { useEffect, useState, type FormEvent } from "react";
import type { FileDropEvent } from "../domain/terminalDrop";
import type { TaskRowPresentation } from "../domain/conductorStage";
import type { ProviderProfile } from "../domain/health";
import {
  gateVerdictLabel,
  type ExecutionMode,
  type LaunchPlan,
  type SessionLogEntry,
  type VerificationOutcome,
} from "../domain/session";
import type { PreferredTerminal } from "../domain/settings";
import { EmbeddedTerminal } from "./EmbeddedTerminal";
import { Spinner, type BusyActionKey } from "./Spinner";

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
  waitingForInputReason: string | null;
  lastVerification: VerificationOutcome | null;
  onChangeProviderOverride: (providerId: string) => void;
  onChangeCapabilities: (text: string) => void;
  onLaunchSession: (initialMessage?: string) => Promise<void>;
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
}

export function ConductorStage({
  row,
  launchPlan,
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
  waitingForInputReason,
  lastVerification,
  onChangeProviderOverride,
  onChangeCapabilities,
  onLaunchSession,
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
  onPtySubscribeData,
  onPtySubscribeExit,
  onSubscribeFileDrop,
  onOpenWorkspaceMemory,
}: ConductorStageProps) {
  const [composerText, setComposerText] = useState("");
  const [showMcpInput, setShowMcpInput] = useState(false);
  const [pauseMode, setPauseMode] = useState(false);
  const [specExpanded, setSpecExpanded] = useState(false);
  const [showCommandPreview, setShowCommandPreview] = useState(false);

  const currentTaskId = row?.task.id ?? null;
  useEffect(() => {
    setSpecExpanded(false);
    setShowCommandPreview(false);
    setPauseMode(false);
  }, [currentTaskId]);

  if (!row) {
    return (
      <main className="flex h-full min-h-0 min-w-0 flex-col items-center justify-center overflow-hidden bg-[var(--bg-stage)] p-8 text-center">
        <p className="text-[14px] font-medium text-[var(--ink-secondary)]">
          Select a task from the queue to inspect its Fresh Context Pack.
        </p>
        <p className="mt-1.5 text-[12px] text-[var(--ink-muted)]">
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

  const gatePillText = activeVerification
    ? `.gate · ${gateVerdictLabel(activeVerification.evaluation.verdict).toLowerCase()}`
    : task.status === "done"
      ? ".gate · passed"
      : latestSession?.status === "failed"
        ? ".gate · failing"
        : task.verification_command
          ? ".gate · ready"
          : ".gate · pending";

  const gatePassed =
    activeVerification?.evaluation.verdict === "passed" ||
    task.status === "done";

  const isLongSpec = task.description.length > 180;
  const hasRunningSession = latestSession?.status === "running";
  const hasInteractivePty = Boolean(
    hasRunningSession && latestSession?.tmux_session,
  );
  const isBusy = launching || busyKey !== null;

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
        <div className="flex min-w-0 items-center gap-2 text-[13px] font-medium text-[var(--ink-body)]">
          <span className="shrink-0">{projectName}</span>
          <span>/</span>
          <strong className="truncate font-semibold text-[var(--ink-primary)]">
            {task.title}
          </strong>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {hasRunningSession && latestSession ? (
            <>
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onVerifyGate(latestSession.id)}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
              >
                {busyKey === "gate" && <Spinner />}
                {busyKey === "gate" ? "Running .gate..." : "Run .gate"}
              </button>
              {task.status !== "done" && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => onMarkDone(task.id)}
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {busyKey === "done" && <Spinner />}
                  {busyKey === "done" ? "Closing..." : "Mark Done"}
                </button>
              )}
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onFailoverSession(latestSession.id)}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--amber)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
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
                  className="inline-flex h-[30px] items-center rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-[12px] font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-50"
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
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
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
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {busyKey === "done" && <Spinner />}
                  {busyKey === "done" ? "Closing..." : "Mark Done"}
                </button>
              )}
              <button
                type="button"
                disabled={isBusy || task.status === "done"}
                onClick={() => void onLaunchSession()}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-[12px] font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-40"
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
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-[11px] text-[var(--ink-body)]">
            0 chat history
          </span>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-[11px] text-[var(--ink-body)]">
            AGENTS.md
          </span>
          <button
            type="button"
            onClick={onOpenWorkspaceMemory}
            className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-[11px] text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)]"
          >
            MEMORY.md
            {launchPlan
              ? ` · ${launchPlan.context_pack.l0_memory_lines} lines`
              : ""}
          </button>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-[11px] text-[var(--green)]">
            {launchPlan
              ? `${launchPlan.mcp_selection.selected_servers.length} MCP (-${Math.round(launchPlan.mcp_selection.estimated_tokens_saved / 1000)}k tok)`
              : "0 MCP (-38k tok)"}
          </span>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-[11px] text-[var(--ink-body)]">
            {launchPlan?.rtk_enabled ? "rtk on" : "rtk off"}
          </span>
        </div>

        {task.status === "awaiting_decision" && (
          <div className="flex shrink-0 flex-col gap-2 rounded-[10px] border border-[var(--border)] border-l-2 border-l-[var(--amber)] bg-[var(--bg-card)] px-4 py-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11.5px] font-semibold text-[var(--amber)]">
                Decision Required (Paused)
              </span>
              <span className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-1.5 py-0.5 text-[9.5px] text-[var(--ink-body)]">
                {row.modelTag}
              </span>
            </div>
            <p className="text-[12.5px] leading-[1.45] text-[var(--ink-primary)]">
              {task.blocked_by ?? "Human decision required before resuming."}
            </p>
            <div className="flex flex-wrap items-center gap-2.5">
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onUnblockTask(task.id)}
                className="inline-flex h-[28px] items-center gap-1.5 rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-[12px] font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:cursor-not-allowed disabled:opacity-50"
              >
                {busyKey === "unblock" && <Spinner />}
                Unblock &amp; Ready
              </button>
              <span className="text-[11px] text-[var(--ink-muted)]">
                Marks task Ready without launching an agent yet.
              </span>
            </div>
          </div>
        )}

        {task.description && (
          <div className="shrink-0 rounded-[10px] border border-[var(--border)] bg-[var(--bg-card)] px-4 py-2.5 text-[12px] leading-relaxed text-[var(--ink-secondary)]">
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
              <div className="mt-1.5 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--ink-muted)]">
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

        <div className="flex flex-1 min-h-0 flex-col overflow-hidden rounded-[10px] border border-[var(--border)] bg-[var(--bg-window)]">
          <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-3.5 py-2">
            <span className="kleiber-mono text-[11px] text-[var(--ink-body)]">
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
                <span className="kleiber-mono inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--amber)]/40 bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--amber)]">
                  <span className="h-[6px] w-[6px] animate-pulse rounded-full bg-[var(--amber)]" />
                  Input needed · {waitingForInputReason}
                </span>
              )}
              {!hasInteractivePty && launchPlan && (
                <button
                  type="button"
                  onClick={() => setShowCommandPreview((v) => !v)}
                  className="kleiber-mono text-[10.5px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                >
                  {showCommandPreview ? "Hide command" : "Command preview"}
                </button>
              )}
              <span
                className={`kleiber-mono rounded-[4px] bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] ${
                  gatePassed ? "text-[var(--green)]" : "text-[var(--amber)]"
                }`}
              >
                {gatePillText}
              </span>
            </div>
          </div>

          {busyLabel && (
            <div className="kleiber-mono flex shrink-0 items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-emblem)] px-3.5 py-2 text-[11px] text-[var(--blue)]">
              <Spinner />
              <span>{busyLabel}</span>
            </div>
          )}

          {activeVerification && (
            <div className="kleiber-mono shrink-0 border-b border-[var(--border-subtle)] bg-[var(--bg-emblem)] px-3.5 py-2 text-[11px]">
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
              tmuxSession={latestSession!.tmux_session!}
              effectiveTheme={effectiveTheme}
              onAttach={onPtyAttach}
              onWrite={onPtyWrite}
              onResize={onPtyResize}
              onDetach={onPtyDetach}
              onOpenUrl={onOpenUrl}
              onSubscribeData={onPtySubscribeData}
              onSubscribeExit={onPtySubscribeExit}
              onSubscribeFileDrop={onSubscribeFileDrop}
            />
          ) : (
            <div className="kleiber-mono flex-1 min-h-0 overflow-y-auto px-4 py-3.5 text-[11.5px] leading-[1.65] text-[var(--ink-body)] whitespace-pre-wrap">
              {latestSession ? (
                <>
                  <div className="text-[var(--blue)]">
                    [{latestSession.provider_name}]{" "}
                    {latestSession.output_summary}
                  </div>
                  {sessionLogs.map((entry, idx) => (
                    <div key={`${entry.timestamp_unix}-${idx}`}>
                      <span className="text-[var(--amber)]">
                        [{entry.stream}]
                      </span>{" "}
                      {entry.message}
                    </div>
                  ))}
                </>
              ) : launchPlan ? (
                <div className="space-y-1.5">
                  <p className="font-sans text-[12.5px] text-[var(--ink-primary)]">
                    Click <strong>Start Agent</strong> to open a live embedded
                    terminal on{" "}
                    <strong>{launchPlan.recommendation.provider_name}</strong>{" "}
                    (<code>{launchPlan.recommendation.model}</code>).
                  </p>
                  <p className="font-sans text-[12px] text-[var(--ink-muted)]">
                    Context Pack: ~{launchPlan.context_pack.estimated_tokens}{" "}
                    tokens · {launchPlan.recommendation.reason}
                  </p>
                  {showCommandPreview && (
                    <div className="mt-2 rounded border border-[var(--border)] bg-[var(--bg-sidebar)] p-2.5 text-[11px] text-[var(--ink-secondary)]">
                      $ {launchPlan.command_preview}
                    </div>
                  )}
                </div>
              ) : (
                <p className="font-sans text-[12px] text-[var(--ink-muted)]">
                  Preparing Fresh Context Pack...
                </p>
              )}
            </div>
          )}
        </div>
      </div>

      {!hasInteractivePty && (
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
              className="w-full bg-transparent text-[13px] text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:outline-none"
            />

            {showMcpInput && (
              <input
                type="text"
                aria-label="Required MCP capabilities"
                placeholder="Optional MCP capabilities (e.g. design, browser)..."
                value={capabilitiesText}
                onChange={(e) => onChangeCapabilities(e.target.value)}
                className="kleiber-mono w-full rounded border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-1 text-[11px] text-[var(--ink-secondary)] placeholder-[var(--ink-ghost)] focus:outline-none"
              />
            )}

            <div className="flex items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <select
                  aria-label="Provider override"
                  value={providerOverride}
                  onChange={(e) => onChangeProviderOverride(e.target.value)}
                  className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] text-[var(--ink-secondary)] focus:outline-none"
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
                  className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
                >
                  {capabilitiesText.trim()
                    ? `MCP: ${capabilitiesText}`
                    : "0 MCP"}
                </button>

                <button
                  type="button"
                  onClick={() => setPauseMode((v) => !v)}
                  className={`kleiber-mono rounded-[4px] border px-2 py-0.5 text-[10.5px] transition ${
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
                className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] text-[12px] text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)] disabled:cursor-not-allowed disabled:opacity-50"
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
