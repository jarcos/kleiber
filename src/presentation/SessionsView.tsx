import { useState, type FormEvent } from "react";
import {
  executionModeLabel,
  gateVerdictLabel,
  sessionStatusLabel,
  type SessionLogEntry,
  type SessionRecord,
  type VerificationOutcome,
} from "../domain/session";

interface SessionsViewProps {
  sessions: SessionRecord[];
  selectedSessionId: string | null;
  logs: SessionLogEntry[];
  tmuxOutput: string | null;
  lastVerification: VerificationOutcome | null;
  onSelectSession: (session: SessionRecord) => Promise<void>;
  onRefreshTmux: (tmuxSession: string) => Promise<void>;
  onSendTmuxInput: (tmuxSession: string, input: string) => Promise<void>;
  onVerifyGate: (sessionId: string) => Promise<void>;
  onFailoverSession: (sessionId: string) => Promise<void>;
}

export function SessionsView({
  sessions,
  selectedSessionId,
  logs,
  tmuxOutput,
  lastVerification,
  onSelectSession,
  onRefreshTmux,
  onSendTmuxInput,
  onVerifyGate,
  onFailoverSession,
}: SessionsViewProps) {
  const [tmuxInput, setTmuxInput] = useState("");
  const selected = sessions.find((s) => s.id === selectedSessionId) ?? null;

  async function handleSend(event: FormEvent) {
    event.preventDefault();
    if (!selected?.tmux_session || !tmuxInput.trim()) return;
    await onSendTmuxInput(selected.tmux_session, tmuxInput.trim());
    setTmuxInput("");
  }

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <section className="space-y-2">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
          Agent Sessions ({sessions.length})
        </h2>
        {sessions.length === 0 ? (
          <p className="rounded-2xl border border-stone-800 bg-stone-900/50 p-4 text-sm text-stone-400">
            No sessions launched yet. Click <strong>Start</strong> on any task
            in the Unified Kanban.
          </p>
        ) : (
          sessions.map((session) => {
            const active = session.id === selectedSessionId;
            return (
              <button
                key={session.id}
                type="button"
                onClick={() => onSelectSession(session)}
                className={`w-full rounded-2xl border p-4 text-left transition ${
                  active
                    ? "border-amber-500/60 bg-stone-900"
                    : "border-stone-800 bg-stone-900/50 hover:bg-stone-900/80"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <p className="text-sm font-medium text-stone-100">
                    {session.provider_name} · <code>{session.model}</code>
                  </p>
                  <span className="rounded-full bg-stone-800 px-2.5 py-0.5 text-[11px] text-amber-300">
                    {sessionStatusLabel(session.status)}
                  </span>
                </div>
                <p className="mt-1 text-xs text-stone-400">
                  {executionModeLabel(session.mode)} · Saved ~
                  {session.estimated_mcp_tokens_saved.toLocaleString()} MCP
                  tokens
                </p>
                <p className="mt-1 text-xs text-stone-500 truncate">
                  {session.output_summary}
                </p>
              </button>
            );
          })
        )}
      </section>

      <section className="space-y-4 rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
          Session Inspector (Append-Only .jsonl &amp; Conductor tmux)
        </h2>

        {selected ? (
          <>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => onVerifyGate(selected.id)}
                className="rounded-lg bg-emerald-500/20 px-3 py-1.5 text-xs font-medium text-emerald-200 hover:bg-emerald-500/30"
              >
                Verify Gate &amp; Close
              </button>
              <button
                type="button"
                onClick={() => onFailoverSession(selected.id)}
                className="rounded-lg bg-amber-500/20 px-3 py-1.5 text-xs font-medium text-amber-200 hover:bg-amber-500/30"
              >
                Failover Provider
              </button>
            </div>

            {lastVerification &&
              lastVerification.session_id === selected.id && (
                <div className="rounded-xl border border-stone-800 bg-stone-950/80 p-3 text-xs">
                  <p className="font-semibold text-amber-200">
                    {gateVerdictLabel(lastVerification.evaluation.verdict)}
                    {lastVerification.evaluation.command
                      ? ` · ${lastVerification.evaluation.command}`
                      : ""}
                  </p>
                  <pre className="mt-1.5 max-h-28 overflow-y-auto font-mono text-[11px] text-stone-300 whitespace-pre-wrap">
                    {lastVerification.evaluation.tail_output}
                  </pre>
                </div>
              )}

            <p className="font-mono text-[11px] text-stone-500 break-all">
              $ {selected.command_preview}
            </p>

            {selected.tmux_session && (
              <div className="space-y-2 rounded-xl border border-stone-800 bg-stone-950/80 p-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-medium text-amber-200">
                    tmux: {selected.tmux_session}
                  </span>
                  <button
                    type="button"
                    onClick={() => onRefreshTmux(selected.tmux_session!)}
                    className="rounded bg-stone-800 px-2.5 py-1 text-[11px] text-stone-200 hover:bg-stone-700"
                  >
                    Refresh pane
                  </button>
                </div>
                <pre className="max-h-40 overflow-y-auto rounded bg-black/70 p-2 font-mono text-[11px] text-emerald-200 whitespace-pre-wrap">
                  {tmuxOutput ?? "(click Refresh pane to read tmux buffer)"}
                </pre>
                <form onSubmit={handleSend} className="flex gap-2">
                  <input
                    type="text"
                    placeholder="Send input to tmux session..."
                    value={tmuxInput}
                    onChange={(e) => setTmuxInput(e.target.value)}
                    className="flex-1 rounded-lg border border-stone-700 bg-stone-900 px-2.5 py-1 text-xs text-stone-100"
                  />
                  <button
                    type="submit"
                    className="rounded-lg bg-amber-500 px-3 py-1 text-xs font-semibold text-stone-950 hover:bg-amber-400"
                  >
                    Send
                  </button>
                </form>
              </div>
            )}

            <div className="space-y-1.5">
              <p className="text-xs text-stone-400">
                Structured log ({logs.length} entries)
              </p>
              <ul className="max-h-56 space-y-1 overflow-y-auto rounded-xl border border-stone-800 bg-stone-950 p-3 font-mono text-[11px]">
                {logs.map((entry, idx) => (
                  <li key={`${entry.timestamp_unix}-${idx}`} className="text-stone-300">
                    <span className="text-amber-400">[{entry.stream}]</span>{" "}
                    {entry.message}
                  </li>
                ))}
              </ul>
            </div>
          </>
        ) : (
          <p className="text-sm text-stone-400">
            Select a session on the left to inspect its structured logs or
            interact with its Conductor <code>tmux</code> pane.
          </p>
        )}
      </section>
    </div>
  );
}
