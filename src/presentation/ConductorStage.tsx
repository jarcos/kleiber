import {
  useEffect,
  useRef,
  useState,
  type ClipboardEvent,
  type FormEvent,
  type KeyboardEvent,
} from "react";
import type { TaskRowPresentation } from "../domain/conductorStage";
import type { ProviderProfile } from "../domain/health";
import {
  executionModeLabel,
  gateVerdictLabel,
  mapKeyboardEventToTmux,
  splitTextWithUrls,
  type ExecutionMode,
  type LaunchPlan,
  type SessionLogEntry,
  type VerificationOutcome,
} from "../domain/session";
import type { PreferredTerminal } from "../domain/settings";

const EXTERNAL_TERMINAL_LABEL: Record<PreferredTerminal, string> = {
  auto: "Open External",
  iterm: "Open in iTerm",
  terminal: "Open in Terminal",
  ghostty: "Open in Ghostty",
  warp: "Open in Warp",
};

const QUICK_TUI_KEYS: { label: string; tmuxKey: string; title: string }[] = [
  { label: "↑", tmuxKey: "Up", title: "Send Up Arrow" },
  { label: "↓", tmuxKey: "Down", title: "Send Down Arrow" },
  { label: "Tab", tmuxKey: "Tab", title: "Send Tab" },
  { label: "Enter", tmuxKey: "Enter", title: "Send Enter" },
  { label: "Esc", tmuxKey: "Escape", title: "Send Escape" },
  { label: "Ctrl+C", tmuxKey: "C-c", title: "Send Ctrl+C" },
];

interface ConductorStageProps {
  row: TaskRowPresentation | null;
  launchPlan: LaunchPlan | null;
  providers: ProviderProfile[];
  preferredTerminal: PreferredTerminal;
  rhythm: ExecutionMode;
  providerOverride: string;
  capabilitiesText: string;
  launching: boolean;
  sessionLogs: SessionLogEntry[];
  tmuxOutput: string | null;
  lastVerification: VerificationOutcome | null;
  onChangeProviderOverride: (providerId: string) => void;
  onChangeCapabilities: (text: string) => void;
  onLaunchSession: () => Promise<void>;
  onUnblockTask: (taskId: string) => Promise<void>;
  onBlockTask: (taskId: string, reason: string) => Promise<void>;
  onMarkDone: (taskId: string) => Promise<void>;
  onVerifyGate: (sessionId: string) => Promise<void>;
  onFailoverSession: (sessionId: string) => Promise<void>;
  onRefreshTmux: (tmuxSession: string) => Promise<void>;
  onOpenTmuxTerminal: (tmuxSession: string) => Promise<void>;
  onSendTmuxInput: (tmuxSession: string, input: string) => Promise<void>;
  onSendTmuxLiteral: (tmuxSession: string, text: string) => Promise<void>;
  onSendTmuxSpecialKey: (tmuxSession: string, key: string) => Promise<void>;
  onOpenWorkspaceMemory: () => void;
}

export function ConductorStage({
  row,
  launchPlan,
  providers,
  preferredTerminal,
  rhythm,
  providerOverride,
  capabilitiesText,
  launching,
  sessionLogs,
  tmuxOutput,
  lastVerification,
  onChangeProviderOverride,
  onChangeCapabilities,
  onLaunchSession,
  onUnblockTask,
  onBlockTask,
  onMarkDone,
  onVerifyGate,
  onFailoverSession,
  onRefreshTmux,
  onOpenTmuxTerminal,
  onSendTmuxInput,
  onSendTmuxLiteral,
  onSendTmuxSpecialKey,
  onOpenWorkspaceMemory,
}: ConductorStageProps) {
  const [composerText, setComposerText] = useState("");
  const [showMcpInput, setShowMcpInput] = useState(false);
  const [specExpanded, setSpecExpanded] = useState(false);
  const [showCommandPreview, setShowCommandPreview] = useState(false);
  const [terminalFocused, setTerminalFocused] = useState(false);
  const terminalRef = useRef<HTMLDivElement | null>(null);

  const currentTaskId = row?.task.id ?? null;
  useEffect(() => {
    setSpecExpanded(false);
    setShowCommandPreview(false);
  }, [currentTaskId]);

  useEffect(() => {
    if (terminalRef.current && tmuxOutput) {
      terminalRef.current.scrollTop = terminalRef.current.scrollHeight;
    }
  }, [tmuxOutput]);

  if (!row) {
    return (
      <main className="flex h-full min-w-0 flex-col items-center justify-center bg-[var(--bg-stage)] p-8 text-center">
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

  async function handleComposerSubmit(event: FormEvent) {
    event.preventDefault();
    const val = composerText.trim();
    if (!val) return;
    if (latestSession?.tmux_session) {
      await onSendTmuxInput(latestSession.tmux_session, val);
    } else {
      await onBlockTask(task.id, val);
    }
    setComposerText("");
  }

  function handleTerminalKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (!latestSession?.tmux_session) return;
    const action = mapKeyboardEventToTmux(
      event.key,
      event.ctrlKey,
      event.metaKey,
      event.shiftKey,
    );
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    if (action.kind === "special") {
      void onSendTmuxSpecialKey(latestSession.tmux_session, action.key);
    } else {
      void onSendTmuxLiteral(latestSession.tmux_session, action.text);
    }
  }

  function handleTerminalPaste(event: ClipboardEvent<HTMLDivElement>) {
    if (!latestSession?.tmux_session) return;
    const pasted = event.clipboardData.getData("text");
    if (!pasted) return;
    event.preventDefault();
    void onSendTmuxLiteral(latestSession.tmux_session, pasted);
  }

  return (
    <main className="flex h-full min-w-0 flex-col bg-[var(--bg-stage)]">
      <header className="flex h-[52px] shrink-0 items-center justify-between gap-3 border-b border-[var(--border)] px-6">
        <div className="flex min-w-0 items-center gap-2 text-[13px] font-medium text-[var(--ink-body)]">
          <span className="shrink-0">{projectName}</span>
          <span>/</span>
          <strong className="truncate font-semibold text-[var(--ink-primary)]">
            {task.title}
          </strong>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {latestSession ? (
            <>
              <button
                type="button"
                onClick={() => onVerifyGate(latestSession.id)}
                className="inline-flex h-[30px] items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)]"
              >
                Run .gate
              </button>
              <button
                type="button"
                onClick={() => onFailoverSession(latestSession.id)}
                className="inline-flex h-[30px] items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--amber)] transition hover:border-[var(--border-hover)]"
              >
                Failover
              </button>
              {latestSession.tmux_session && (
                <>
                  <button
                    type="button"
                    onClick={() => onRefreshTmux(latestSession.tmux_session!)}
                    className="inline-flex h-[30px] items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--ink-primary)] transition hover:border-[var(--border-hover)]"
                  >
                    Refresh
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      onOpenTmuxTerminal(latestSession.tmux_session!)
                    }
                    className="inline-flex h-[30px] items-center rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-[12px] font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)]"
                  >
                    {EXTERNAL_TERMINAL_LABEL[preferredTerminal]}
                  </button>
                </>
              )}
            </>
          ) : (
            <>
              {task.status !== "done" && (
                <button
                  type="button"
                  onClick={() => onMarkDone(task.id)}
                  className="inline-flex h-[30px] items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)]"
                >
                  Mark Done
                </button>
              )}
              <button
                type="button"
                disabled={launching || task.status === "done"}
                onClick={onLaunchSession}
                className="inline-flex h-[30px] items-center rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-[12px] font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)] disabled:opacity-40"
              >
                {launching
                  ? "Starting..."
                  : rhythm === "conductor"
                    ? "Start Agent"
                    : "Run Autonomous"}
              </button>
            </>
          )}
        </div>
      </header>

      <div className="flex flex-1 flex-col gap-4 overflow-y-auto px-6 py-5">
        <div className="flex flex-wrap items-center gap-2">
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
          <div className="flex flex-col gap-2.5 rounded-[10px] border border-[var(--border)] border-l-2 border-l-[var(--amber)] bg-[var(--bg-card)] px-[18px] py-4">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11.5px] font-semibold text-[var(--amber)]">
                Decision Required (Paused)
              </span>
              <span className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-1.5 py-0.5 text-[9.5px] text-[var(--ink-body)]">
                {row.modelTag}
              </span>
            </div>
            <p className="text-[13px] leading-[1.5] text-[var(--ink-primary)]">
              {task.blocked_by ?? "Human decision required before resuming."}
            </p>
            <div className="flex flex-wrap items-center gap-2.5 pt-0.5">
              <button
                type="button"
                onClick={() => onUnblockTask(task.id)}
                className="inline-flex h-[30px] items-center rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-[12px] font-medium text-[var(--btn-primary-ink)] transition hover:bg-[var(--btn-primary-hover)]"
              >
                Unblock &amp; Ready
              </button>
              <span className="text-[11px] text-[var(--ink-muted)]">
                Marks task Ready without launching an agent yet.
              </span>
            </div>
          </div>
        )}

        {task.description && (
          <div className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-card)] px-4 py-3 text-[12.5px] leading-relaxed text-[var(--ink-secondary)]">
            <p
              className={
                specExpanded || !isLongSpec
                  ? "whitespace-pre-wrap"
                  : "line-clamp-2 whitespace-pre-wrap"
              }
            >
              {task.description}
            </p>
            <div className="mt-2 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--ink-muted)]">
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
          </div>
        )}

        <div className="flex flex-1 min-h-[260px] flex-col overflow-hidden rounded-[10px] border border-[var(--border)] bg-[var(--bg-window)]">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-3.5 py-2">
            <span className="kleiber-mono text-[11px] text-[var(--ink-body)]">
              {latestSession?.tmux_session
                ? `Agent session · ${latestSession.tmux_session}`
                : latestSession
                  ? `${executionModeLabel(latestSession.mode)} · ${latestSession.model}`
                  : launchPlan
                    ? `Ready · ${launchPlan.recommendation.provider_name.split(" (")[0]} (${launchPlan.recommendation.model})`
                    : "Agent Session"}
            </span>
            <div className="flex items-center gap-2">
              {!latestSession && launchPlan && (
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

          {latestSession?.tmux_session && (
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-emblem)] px-3.5 py-1.5">
              <div
                role="toolbar"
                aria-label="Interactive terminal keys"
                className="flex flex-wrap items-center gap-1"
              >
                {QUICK_TUI_KEYS.map((item) => (
                  <button
                    key={item.tmuxKey}
                    type="button"
                    title={item.title}
                    aria-label={item.title}
                    onClick={() =>
                      void onSendTmuxSpecialKey(
                        latestSession.tmux_session!,
                        item.tmuxKey,
                      )
                    }
                    className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
                  >
                    {item.label}
                  </button>
                ))}
              </div>
              <span
                className={`kleiber-mono text-[10px] ${
                  terminalFocused
                    ? "text-[var(--blue)]"
                    : "text-[var(--ink-muted)]"
                }`}
              >
                {terminalFocused
                  ? "Keyboard active · ↑ ↓ Tab Enter Esc · ⌘V paste"
                  : "Click terminal to navigate with keyboard"}
              </span>
            </div>
          )}

          <div
            ref={terminalRef}
            tabIndex={latestSession?.tmux_session ? 0 : undefined}
            role={latestSession?.tmux_session ? "application" : undefined}
            aria-label={
              latestSession?.tmux_session
                ? "Interactive agent terminal"
                : undefined
            }
            onFocus={() => setTerminalFocused(true)}
            onBlur={() => setTerminalFocused(false)}
            onKeyDown={handleTerminalKeyDown}
            onPaste={handleTerminalPaste}
            className={`kleiber-mono flex-1 overflow-y-auto px-4 py-3.5 text-[11.5px] leading-[1.6] text-[var(--ink-body)] whitespace-pre-wrap outline-none transition ${
              latestSession?.tmux_session
                ? "cursor-text focus:ring-1 focus:ring-inset focus:ring-[var(--blue)]"
                : ""
            }`}
          >
            {activeVerification && (
              <div className="mb-3 rounded border border-[var(--border)] bg-[var(--bg-emblem)] p-2.5">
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
                <p className="mt-1 text-[var(--ink-secondary)]">
                  {activeVerification.evaluation.tail_output}
                </p>
              </div>
            )}

            {tmuxOutput ? (
              <div className="text-[var(--ink-primary)] break-words">
                {splitTextWithUrls(tmuxOutput).map((seg, idx) =>
                  seg.isUrl ? (
                    <a
                      key={idx}
                      href={seg.text}
                      target="_blank"
                      rel="noreferrer"
                      onClick={(e) => e.stopPropagation()}
                      className="text-[var(--blue)] underline hover:opacity-80"
                    >
                      {seg.text}
                    </a>
                  ) : (
                    <span key={idx}>{seg.text}</span>
                  ),
                )}
              </div>
            ) : latestSession ? (
              <>
                <div className="text-[var(--blue)]">
                  [{latestSession.provider_name}] {latestSession.output_summary}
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
                  Click <strong>Start Agent</strong> to open a fresh-context
                  session on{" "}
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
        </div>
      </div>

      <div className="shrink-0 px-6 pb-4">
        <form
          onSubmit={handleComposerSubmit}
          className="flex flex-col gap-2.5 rounded-[6px] border border-[var(--border)] bg-[var(--bg-composer)] px-3.5 pb-2.5 pt-3 transition focus-within:border-[var(--border-hover)]"
        >
          <input
            type="text"
            aria-label="Guide Conductor"
            placeholder={
              latestSession?.tmux_session
                ? "Message the running agent directly..."
                : "Write a blocker note to pause this task (or click Start Agent above)..."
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
                {capabilitiesText.trim() ? `MCP: ${capabilitiesText}` : "0 MCP"}
              </button>
            </div>

            <button
              type="submit"
              aria-label="Send to Conductor"
              className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] text-[12px] text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
            >
              →
            </button>
          </div>
        </form>
      </div>
    </main>
  );
}
