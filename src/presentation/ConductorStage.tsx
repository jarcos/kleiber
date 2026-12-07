import { useState, type FormEvent } from "react";
import type { TaskRowPresentation } from "../domain/conductorStage";
import type { ProviderProfile } from "../domain/health";
import {
  executionModeLabel,
  gateVerdictLabel,
  type ExecutionMode,
  type LaunchPlan,
  type SessionLogEntry,
  type VerificationOutcome,
} from "../domain/session";

interface ConductorStageProps {
  row: TaskRowPresentation | null;
  launchPlan: LaunchPlan | null;
  providers: ProviderProfile[];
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
  onSendTmuxInput: (tmuxSession: string, input: string) => Promise<void>;
  onOpenWorkspaceMemory: () => void;
}

export function ConductorStage({
  row,
  launchPlan,
  providers,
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
  onSendTmuxInput,
  onOpenWorkspaceMemory,
}: ConductorStageProps) {
  const [composerText, setComposerText] = useState("");
  const [showMcpInput, setShowMcpInput] = useState(false);

  if (!row) {
    return (
      <main className="flex h-full min-w-0 flex-col items-center justify-center bg-[#202020] p-8 text-center">
        <p className="text-[14px] font-medium text-[#e5e5e5]">
          Select a task from the queue to inspect its Fresh Context Pack.
        </p>
        <p className="mt-1.5 text-[12px] text-[#707070]">
          Press <kbd className="kleiber-mono rounded bg-[#272727] px-1.5 py-0.5 text-[#f5f5f5]">⌘K</kbd> anytime to jump across workspaces or launch tasks.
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
          ? `.gate · ready`
          : ".gate · pending";

  const gatePassed =
    activeVerification?.evaluation.verdict === "passed" ||
    task.status === "done";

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

  return (
    <main className="flex h-full min-w-0 flex-col bg-[#202020]">
      <header className="flex h-[52px] shrink-0 items-center justify-between gap-3 border-b border-[#2a2a2a] px-6">
        <div className="flex min-w-0 items-center gap-2 text-[13px] font-medium text-[#929292]">
          <span className="shrink-0">{projectName}</span>
          <span>/</span>
          <strong className="truncate font-semibold text-[#f5f5f5]">
            {task.title}
          </strong>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {latestSession ? (
            <>
              <button
                type="button"
                onClick={() => onVerifyGate(latestSession.id)}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] font-medium text-[#f5f5f5] transition hover:border-[#3a3a3a]"
              >
                Run .gate
              </button>
              <button
                type="button"
                onClick={() => onFailoverSession(latestSession.id)}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] font-medium text-[#d29922] transition hover:border-[#3a3a3a]"
              >
                Failover
              </button>
              {latestSession.tmux_session && (
                <button
                  type="button"
                  onClick={() => onRefreshTmux(latestSession.tmux_session!)}
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[#f5f5f5] bg-[#f5f5f5] px-3 text-[12px] font-medium text-[#111111] transition hover:bg-[#e5e5e5]"
                >
                  Refresh tmux
                </button>
              )}
            </>
          ) : (
            <>
              {task.status !== "done" && (
                <button
                  type="button"
                  onClick={() => onMarkDone(task.id)}
                  className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] font-medium text-[#e5e5e5] transition hover:border-[#3a3a3a]"
                >
                  Mark Done
                </button>
              )}
              <button
                type="button"
                disabled={launching || task.status === "done"}
                onClick={onLaunchSession}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] border border-[#f5f5f5] bg-[#f5f5f5] px-3 text-[12px] font-medium text-[#111111] transition hover:bg-[#e5e5e5] disabled:opacity-40"
              >
                {launching
                  ? "Launching..."
                  : rhythm === "conductor"
                    ? "Launch tmux"
                    : "Run Autonomous"}
              </button>
            </>
          )}
        </div>
      </header>

      <div className="flex flex-1 flex-col gap-4 overflow-y-auto px-6 py-5">
        <div className="flex flex-wrap items-center gap-2">
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1 text-[11px] text-[#929292]">
            0 chat history
          </span>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1 text-[11px] text-[#929292]">
            AGENTS.md
          </span>
          <button
            type="button"
            onClick={onOpenWorkspaceMemory}
            className="kleiber-mono inline-flex items-center rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1 text-[11px] text-[#e5e5e5] transition hover:border-[#3a3a3a]"
          >
            MEMORY.md
            {launchPlan ? ` · ${launchPlan.context_pack.l0_memory_lines} lines` : ""}
          </button>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1 text-[11px] text-[#3fb950]">
            {launchPlan
              ? `${launchPlan.mcp_selection.selected_servers.length} MCP (-${Math.round(launchPlan.mcp_selection.estimated_tokens_saved / 1000)}k tok)`
              : "0 MCP (-38k tok)"}
          </span>
          <span className="kleiber-mono inline-flex items-center rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1 text-[11px] text-[#929292]">
            {launchPlan?.rtk_enabled ? "rtk on" : "rtk off"}
          </span>
        </div>

        {task.status === "awaiting_decision" && (
          <div className="flex flex-col gap-3 rounded-[10px] border border-[#2a2a2a] border-l-2 border-l-[#d29922] bg-[#252525] px-[18px] py-4">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11.5px] font-semibold text-[#d29922]">
                Decision Required
              </span>
              <span className="kleiber-mono rounded-[4px] border border-[#2a2a2a] bg-[#272727] px-1.5 py-0.5 text-[9.5px] text-[#929292]">
                {row.modelTag}
              </span>
            </div>
            <p className="text-[13.5px] leading-[1.5] text-[#f5f5f5]">
              {task.blocked_by ?? "Human decision required before resuming."}
            </p>
            <div className="flex flex-wrap gap-2.5">
              <button
                type="button"
                onClick={() => onUnblockTask(task.id)}
                className="inline-flex h-[30px] items-center rounded-[5px] border border-[#f5f5f5] bg-[#f5f5f5] px-3 text-[12px] font-medium text-[#111111] transition hover:bg-[#e5e5e5]"
              >
                Unblock &amp; Ready
              </button>
              <button
                type="button"
                onClick={onOpenWorkspaceMemory}
                className="inline-flex h-[30px] items-center rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] font-medium text-[#f5f5f5] transition hover:border-[#3a3a3a]"
              >
                Edit MEMORY.md
              </button>
            </div>
          </div>
        )}

        {task.description && (
          <div className="rounded-[10px] border border-[#2a2a2a] bg-[#1b1b1b] px-4 py-3 text-[12.5px] leading-relaxed text-[#e5e5e5]">
            <p className="whitespace-pre-wrap">{task.description}</p>
            {(task.verification_command || task.depends_on.length > 0) && (
              <div className="mt-2.5 flex flex-wrap gap-3 border-t border-[#242424] pt-2 text-[11px] text-[#707070]">
                {task.verification_command && (
                  <span>
                    Check:{" "}
                    <code className="kleiber-mono text-[#929292]">
                      {task.verification_command}
                    </code>
                  </span>
                )}
                {task.depends_on.length > 0 && (
                  <span>Depends on: {task.depends_on.join(", ")}</span>
                )}
              </div>
            )}
          </div>
        )}

        <div className="flex flex-col overflow-hidden rounded-[10px] border border-[#2a2a2a] bg-[#151515]">
          <div className="flex items-center justify-between border-b border-[#242424] bg-[#161616] px-3.5 py-2">
            <span className="kleiber-mono text-[11px] text-[#929292]">
              {latestSession?.tmux_session
                ? `tmux · ${latestSession.tmux_session}`
                : latestSession
                  ? `${executionModeLabel(latestSession.mode)} · ${latestSession.model}`
                  : "Fresh Context Pack Preview"}
            </span>
            <span
              className={`kleiber-mono rounded-[4px] bg-[#272727] px-2 py-0.5 text-[10.5px] ${
                gatePassed ? "text-[#3fb950]" : "text-[#d29922]"
              }`}
            >
              {gatePillText}
            </span>
          </div>

          <div className="kleiber-mono max-h-[340px] overflow-y-auto px-4 py-3.5 text-[11.5px] leading-[1.65] text-[#929292] whitespace-pre-wrap">
            {activeVerification && (
              <div className="mb-3 rounded border border-[#2a2a2a] bg-[#1c1c1c] p-2.5">
                <p
                  className={
                    activeVerification.evaluation.verdict === "passed"
                      ? "text-[#3fb950]"
                      : "text-[#d29922]"
                  }
                >
                  $ {activeVerification.evaluation.command ?? "sh .gate"} →{" "}
                  {gateVerdictLabel(activeVerification.evaluation.verdict)}
                </p>
                <p className="mt-1 text-[#e5e5e5]">
                  {activeVerification.evaluation.tail_output}
                </p>
              </div>
            )}

            {tmuxOutput ? (
              <div className="text-[#e5e5e5]">{tmuxOutput}</div>
            ) : latestSession ? (
              <>
                <div className="text-[#f5f5f5]">
                  $ {latestSession.command_preview}
                </div>
                <div className="mt-1 text-[#388bfd]">
                  [{latestSession.provider_name}] {latestSession.output_summary}
                </div>
                {sessionLogs.map((entry, idx) => (
                  <div key={`${entry.timestamp_unix}-${idx}`}>
                    <span className="text-[#d29922]">[{entry.stream}]</span>{" "}
                    {entry.message}
                  </div>
                ))}
              </>
            ) : launchPlan ? (
              <>
                <div className="text-[#388bfd]">
                  [kleiber] Fresh context pack ready (~
                  {launchPlan.context_pack.estimated_tokens} tokens, 0 chat
                  history).
                </div>
                <div className="mt-1 text-[#f5f5f5]">
                  $ {launchPlan.command_preview}
                </div>
                <div className="mt-2 text-[#929292]">
                  {launchPlan.recommendation.provider_name} ·{" "}
                  {launchPlan.recommendation.model} —{" "}
                  {launchPlan.recommendation.reason}
                </div>
              </>
            ) : (
              <div>[kleiber] Preparing deterministic Fresh Context Pack...</div>
            )}
          </div>
        </div>
      </div>

      <div className="shrink-0 px-6 pb-4">
        <form
          onSubmit={handleComposerSubmit}
          className="flex flex-col gap-2.5 rounded-[6px] border border-[#2a2a2a] bg-[#242424] px-3.5 pb-2.5 pt-3 transition focus-within:border-[#3a3a3a]"
        >
          <input
            type="text"
            aria-label="Guide Conductor"
            placeholder={
              latestSession?.tmux_session
                ? "Guide Conductor tmux session or press ⌘K..."
                : "Add a human decision blocker note or press ⌘K..."
            }
            value={composerText}
            onChange={(e) => setComposerText(e.target.value)}
            className="w-full bg-transparent text-[13px] text-[#f5f5f5] placeholder-[#62626b] focus:outline-none"
          />

          {showMcpInput && (
            <input
              type="text"
              aria-label="Required MCP capabilities"
              placeholder="Optional MCP capabilities (e.g. design, browser)..."
              value={capabilitiesText}
              onChange={(e) => onChangeCapabilities(e.target.value)}
              className="kleiber-mono w-full rounded border border-[#2a2a2a] bg-[#161616] px-2.5 py-1 text-[11px] text-[#e5e5e5] placeholder-[#62626b] focus:outline-none"
            />
          )}

          <div className="flex items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <select
                aria-label="Provider override"
                value={providerOverride}
                onChange={(e) => onChangeProviderOverride(e.target.value)}
                className="kleiber-mono rounded-[4px] border border-[#2a2a2a] bg-[#272727] px-2 py-0.5 text-[10.5px] text-[#e5e5e5] focus:outline-none"
              >
                <option value="">
                  Auto:{" "}
                  {launchPlan?.recommendation.provider_name.split(" (")[0] ??
                    "Smart Router"}{" "}
                  · {launchPlan?.recommendation.model ?? row.task.complexity}
                </option>
                {providers.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.display_name}
                  </option>
                ))}
              </select>

              <button
                type="button"
                onClick={() => setShowMcpInput((v) => !v)}
                className="kleiber-mono rounded-[4px] border border-[#2a2a2a] bg-[#272727] px-2 py-0.5 text-[10.5px] text-[#929292] hover:text-[#f5f5f5]"
              >
                {capabilitiesText.trim() ? `MCP: ${capabilitiesText}` : "0 MCP"}
              </button>
            </div>

            <button
              type="submit"
              aria-label="Send to Conductor"
              className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[5px] border border-[#2a2a2a] bg-[#272727] text-[12px] text-[#e5e5e5] transition hover:border-[#3a3a3a] hover:text-[#f5f5f5]"
            >
              →
            </button>
          </div>
        </form>
      </div>
    </main>
  );
}
