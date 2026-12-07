import { useState, type FormEvent } from "react";
import { complexityLabel } from "../domain/health";
import {
  proposalKindLabel,
  proposalStatusLabel,
  type BatchRunReport,
  type BatchRunRequest,
  type TelemetryOverview,
} from "../domain/orchestrator";
import type { Project } from "../domain/portfolio";
import { gateVerdictLabel } from "../domain/session";

interface OrchestratorViewProps {
  projects: Project[];
  overview: TelemetryOverview | null;
  lastBatch: BatchRunReport | null;
  runningBatch: boolean;
  onRunBatch: (request: BatchRunRequest) => Promise<void>;
  onAnalyzeProposals: () => Promise<void>;
  onDecideProposal: (proposalId: string, approve: boolean) => Promise<void>;
}

export function OrchestratorView({
  projects,
  overview,
  lastBatch,
  runningBatch,
  onRunBatch,
  onAnalyzeProposals,
  onDecideProposal,
}: OrchestratorViewProps) {
  const [projectId, setProjectId] = useState("");
  const [maxTasks, setMaxTasks] = useState(2);

  async function handleRun(event: FormEvent) {
    event.preventDefault();
    await onRunBatch({
      project_id: projectId || null,
      max_tasks: maxTasks,
    });
  }

  const proposals = overview?.proposals ?? [];
  const byModel = overview?.by_model ?? [];

  return (
    <div className="space-y-6">
      <section className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
          Bounded Autonomous Orchestrator Queue
        </h2>
        <p className="mt-1 text-xs text-stone-400">
          Runs up to 5 eligible To-Do tasks in Orchestrator mode with
          deterministic <code>.gate</code> verification, retry caps, automatic
          human escalation, and optional <code>ntfy</code> mobile alerts.
        </p>

        <form
          onSubmit={handleRun}
          className="mt-4 flex flex-wrap items-center gap-3"
        >
          <select
            aria-label="Batch project scope"
            value={projectId}
            onChange={(e) => setProjectId(e.target.value)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-xs text-stone-100"
          >
            <option value="">All prioritized &amp; eligible projects</option>
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>

          <label className="flex items-center gap-2 text-xs text-stone-300">
            Max tasks
            <select
              aria-label="Batch max tasks"
              value={maxTasks}
              onChange={(e) => setMaxTasks(Number(e.target.value))}
              className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
            >
              {[1, 2, 3, 4, 5].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </label>

          <button
            type="submit"
            disabled={runningBatch}
            className="rounded-lg bg-amber-500 px-3.5 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400 disabled:opacity-50"
          >
            {runningBatch ? "Running batch..." : "Run Autonomous Batch"}
          </button>
        </form>

        {lastBatch && (
          <div className="mt-4 space-y-2 rounded-xl border border-stone-800 bg-stone-950/70 p-3 text-xs">
            <p className="font-medium text-amber-200">
              Batch result: {lastBatch.attempted} attempted · {lastBatch.closed}{" "}
              closed green · {lastBatch.blocked} escalated
              {lastBatch.notified ? " · ntfy sent" : ""}
            </p>
            <ul className="space-y-1 text-stone-300">
              {lastBatch.outcomes.map((o) => (
                <li key={o.task_id}>
                  <strong>{o.task_title}</strong> —{" "}
                  {gateVerdictLabel(o.verdict)} ({o.attempts} attempt
                  {o.attempts === 1 ? "" : "s"})
                  {o.blocked_reason ? ` · ${o.blocked_reason}` : ""}
                </li>
              ))}
            </ul>
          </div>
        )}
      </section>

      <section className="grid gap-3 sm:grid-cols-3">
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Verified Runs</p>
          <p className="mt-1 text-2xl font-semibold text-stone-100">
            {overview?.total_runs ?? 0}
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">First-Try Gate Pass Rate</p>
          <p className="mt-1 text-2xl font-semibold text-emerald-300">
            {overview?.pass_rate_pct ?? 0}%
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Zero-Bloat MCP Tokens Saved</p>
          <p className="mt-1 text-2xl font-semibold text-amber-300">
            ~{(overview?.total_mcp_tokens_saved ?? 0).toLocaleString()}
          </p>
        </div>
      </section>

      <section className="grid gap-4 lg:grid-cols-2">
        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Performance by Provider &amp; Model
          </h2>
          {byModel.length === 0 ? (
            <p className="mt-3 text-sm text-stone-400">
              Complete or verify sessions to collect per-model telemetry.
            </p>
          ) : (
            <ul className="mt-3 space-y-2">
              {byModel.map((row) => (
                <li
                  key={`${row.provider_id}-${row.model}-${row.complexity}`}
                  className="flex items-center justify-between gap-2 rounded-xl border border-stone-800 bg-stone-950/60 p-3 text-xs"
                >
                  <div>
                    <p className="font-medium text-stone-100">
                      {row.provider_name} · <code>{row.model}</code>
                    </p>
                    <p className="text-stone-500">
                      {complexityLabel(row.complexity)} · {row.total_runs} runs
                      · avg {row.avg_duration_secs}s
                    </p>
                  </div>
                  <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 font-medium text-emerald-300">
                    {row.pass_rate_pct}% green
                  </span>
                </li>
              ))}
            </ul>
          )}
        </article>

        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
              Self-Improvement Proposals ({proposals.length})
            </h2>
            <button
              type="button"
              onClick={onAnalyzeProposals}
              className="rounded-lg bg-stone-800 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-700"
            >
              Analyze Now
            </button>
          </div>
          {proposals.length === 0 ? (
            <p className="mt-3 text-sm text-stone-400">
              No routing or memory improvement proposals yet.
            </p>
          ) : (
            <ul className="mt-3 space-y-2.5">
              {proposals.map((prop) => (
                <li
                  key={prop.id}
                  className="space-y-2 rounded-xl border border-stone-800 bg-stone-950/60 p-3 text-xs"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-semibold text-amber-200">
                      {prop.title}
                    </span>
                    <span className="rounded-full bg-stone-800 px-2 py-0.5 text-[11px] text-stone-300">
                      {proposalKindLabel(prop.kind)} ·{" "}
                      {proposalStatusLabel(prop.status)}
                    </span>
                  </div>
                  <p className="text-stone-400">{prop.rationale}</p>
                  <p className="text-stone-300">{prop.suggested_change}</p>
                  {prop.status === "pending" && (
                    <div className="flex gap-2">
                      <button
                        type="button"
                        onClick={() => onDecideProposal(prop.id, true)}
                        className="rounded-lg bg-emerald-500/20 px-2.5 py-1 text-emerald-200 hover:bg-emerald-500/30"
                      >
                        Approve
                      </button>
                      <button
                        type="button"
                        onClick={() => onDecideProposal(prop.id, false)}
                        className="rounded-lg bg-stone-800 px-2.5 py-1 text-stone-300 hover:bg-stone-700"
                      >
                        Dismiss
                      </button>
                    </div>
                  )}
                </li>
              ))}
            </ul>
          )}
        </article>
      </section>
    </div>
  );
}
