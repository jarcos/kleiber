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
    <main className="flex h-full min-w-0 flex-col bg-[#202020]">
      <header className="flex h-[52px] shrink-0 items-center justify-between border-b border-[#2a2a2a] px-6">
        <div className="flex items-center gap-2 text-[13px] font-medium text-[#929292]">
          <span>Kleiber</span>
          <span>/</span>
          <strong className="font-semibold text-[#f5f5f5]">
            Orchestrator &amp; Insights
          </strong>
        </div>
        <button
          type="button"
          onClick={onAnalyzeProposals}
          className="h-[30px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] font-medium text-[#f5f5f5] hover:border-[#3a3a3a]"
        >
          Analyze Telemetry
        </button>
      </header>

      <div className="flex flex-1 flex-col gap-5 overflow-y-auto px-6 py-5">
        <section className="rounded-[10px] border border-[#2a2a2a] bg-[#161616] p-4">
          <p className="text-[11px] font-medium uppercase tracking-[0.4px] text-[#707070]">
            Bounded Autonomous Queue (1–5 Eligible Tasks)
          </p>
          <p className="mt-1 text-[12px] text-[#929292]">
            Runs prioritized To-Do tasks in Orchestrator mode with deterministic{" "}
            <code className="kleiber-mono text-[#e5e5e5]">.gate</code>{" "}
            verification, 2-retry cap, human escalation, and optional{" "}
            <code className="kleiber-mono text-[#e5e5e5]">ntfy</code> push.
          </p>

          <form
            onSubmit={handleRun}
            className="mt-3.5 flex flex-wrap items-center gap-2.5"
          >
            <select
              aria-label="Batch project scope"
              value={projectId}
              onChange={(e) => setProjectId(e.target.value)}
              className="rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1.5 text-[12px] text-[#e5e5e5]"
            >
              <option value="">All focused &amp; eligible workspaces</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>

            <label className="flex items-center gap-2 text-[12px] text-[#929292]">
              Max tasks
              <select
                aria-label="Batch max tasks"
                value={maxTasks}
                onChange={(e) => setMaxTasks(Number(e.target.value))}
                className="rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1.5 text-[12px] text-[#e5e5e5]"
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
              className="h-[30px] rounded-[5px] bg-[#f5f5f5] px-3.5 text-[12px] font-medium text-[#111111] hover:bg-[#e5e5e5] disabled:opacity-40"
            >
              {runningBatch ? "Running batch..." : "Run Autonomous Batch"}
            </button>
          </form>

          {lastBatch && (
            <div className="mt-3.5 space-y-1.5 rounded-[8px] border border-[#2a2a2a] bg-[#151515] p-3 text-[12px]">
              <p className="font-medium text-[#3fb950]">
                Batch result: {lastBatch.attempted} attempted ·{" "}
                {lastBatch.closed} closed green · {lastBatch.blocked} escalated
                {lastBatch.notified ? " · ntfy sent" : ""}
              </p>
              <ul className="space-y-1 text-[#929292]">
                {lastBatch.outcomes.map((o) => (
                  <li key={o.task_id}>
                    <strong className="text-[#f5f5f5]">{o.task_title}</strong> —{" "}
                    {gateVerdictLabel(o.verdict)} ({o.attempts} attempt
                    {o.attempts === 1 ? "" : "s"})
                  </li>
                ))}
              </ul>
            </div>
          )}
        </section>

        <section className="grid gap-3 sm:grid-cols-3">
          <div className="rounded-[10px] border border-[#2a2a2a] bg-[#161616] p-4">
            <p className="text-[11px] uppercase tracking-[0.4px] text-[#707070]">
              Verified Runs
            </p>
            <p className="kleiber-mono mt-1 text-2xl font-semibold text-[#f5f5f5]">
              {overview?.total_runs ?? 0}
            </p>
          </div>
          <div className="rounded-[10px] border border-[#2a2a2a] bg-[#161616] p-4">
            <p className="text-[11px] uppercase tracking-[0.4px] text-[#707070]">
              First-Try Gate Pass Rate
            </p>
            <p className="kleiber-mono mt-1 text-2xl font-semibold text-[#3fb950]">
              {overview?.pass_rate_pct ?? 0}%
            </p>
          </div>
          <div className="rounded-[10px] border border-[#2a2a2a] bg-[#161616] p-4">
            <p className="text-[11px] uppercase tracking-[0.4px] text-[#707070]">
              Zero-Bloat MCP Tokens Saved
            </p>
            <p className="kleiber-mono mt-1 text-2xl font-semibold text-[#d29922]">
              ~{(overview?.total_mcp_tokens_saved ?? 0).toLocaleString()}
            </p>
          </div>
        </section>

        <section className="grid gap-4 lg:grid-cols-2">
          <article className="rounded-[10px] border border-[#2a2a2a] bg-[#161616] p-4">
            <h2 className="text-[11px] font-medium uppercase tracking-[0.4px] text-[#707070]">
              Performance by Provider &amp; Model
            </h2>
            {byModel.length === 0 ? (
              <p className="mt-3 text-[12px] text-[#707070]">
                Verify sessions with .gate to collect per-model pass rates.
              </p>
            ) : (
              <ul className="mt-3 space-y-2">
                {byModel.map((row) => (
                  <li
                    key={`${row.provider_id}-${row.model}-${row.complexity}`}
                    className="flex items-center justify-between gap-2 rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-3 py-2.5 text-[12px]"
                  >
                    <div>
                      <p className="font-medium text-[#f5f5f5]">
                        {row.provider_name} ·{" "}
                        <code className="kleiber-mono text-[11px] text-[#929292]">
                          {row.model}
                        </code>
                      </p>
                      <p className="text-[11px] text-[#707070]">
                        {complexityLabel(row.complexity)} · {row.total_runs}{" "}
                        runs · avg {row.avg_duration_secs}s
                      </p>
                    </div>
                    <span className="kleiber-mono rounded-[4px] bg-[#272727] px-2 py-0.5 text-[11px] text-[#3fb950]">
                      {row.pass_rate_pct}% green
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </article>

          <article className="rounded-[10px] border border-[#2a2a2a] bg-[#161616] p-4">
            <h2 className="text-[11px] font-medium uppercase tracking-[0.4px] text-[#707070]">
              Self-Improvement Proposals ({proposals.length})
            </h2>
            {proposals.length === 0 ? (
              <p className="mt-3 text-[12px] text-[#707070]">
                No routing or MEMORY.md guardrail proposals pending.
              </p>
            ) : (
              <ul className="mt-3 space-y-2.5">
                {proposals.map((prop) => (
                  <li
                    key={prop.id}
                    className="space-y-2 rounded-[8px] border border-[#2a2a2a] border-l-2 border-l-[#a371f7] bg-[#252525] p-3 text-[12px]"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-semibold text-[#f5f5f5]">
                        {prop.title}
                      </span>
                      <span className="kleiber-mono rounded-[4px] bg-[#272727] px-2 py-0.5 text-[10px] text-[#929292]">
                        {proposalKindLabel(prop.kind)} ·{" "}
                        {proposalStatusLabel(prop.status)}
                      </span>
                    </div>
                    <p className="text-[#929292]">{prop.rationale}</p>
                    <p className="text-[#e5e5e5]">{prop.suggested_change}</p>
                    {prop.status === "pending" && (
                      <div className="flex gap-2">
                        <button
                          type="button"
                          onClick={() => onDecideProposal(prop.id, true)}
                          className="h-[26px] rounded-[5px] bg-[#f5f5f5] px-2.5 text-[11.5px] font-medium text-[#111111] hover:bg-[#e5e5e5]"
                        >
                          Approve
                        </button>
                        <button
                          type="button"
                          onClick={() => onDecideProposal(prop.id, false)}
                          className="h-[26px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-2.5 text-[11.5px] text-[#e5e5e5] hover:border-[#3a3a3a]"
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
    </main>
  );
}
