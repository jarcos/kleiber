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
import { gateVerdictLabel, sessionStatusLabel } from "../domain/session";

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
    <main className="flex h-full min-w-0 flex-col bg-[var(--bg-stage)]">
      <header className="flex h-[52px] shrink-0 items-center justify-between border-b border-[var(--border)] px-6">
        <div className="flex items-center gap-2 text-ui-13 font-medium text-[var(--ink-body)]">
          <span>Kleiber</span>
          <span>/</span>
          <strong className="font-semibold text-[var(--ink-primary)]">
            Orchestrator &amp; Insights
          </strong>
        </div>
        <button
          type="button"
          onClick={onAnalyzeProposals}
          className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)]"
        >
          Analyze Telemetry
        </button>
      </header>

      <div className="flex flex-1 flex-col gap-5 overflow-y-auto px-6 py-5">
        <section className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4">
          <p className="text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
            Bounded Autonomous Queue (1–5 Eligible Tasks)
          </p>
          <p className="mt-1 text-ui-12 text-[var(--ink-body)]">
            Runs prioritized To-Do tasks in Orchestrator mode with deterministic{" "}
            <code className="kleiber-mono text-[var(--ink-secondary)]">
              .gate
            </code>{" "}
            verification, two attempts per task, human escalation, and optional{" "}
            <code className="kleiber-mono text-[var(--ink-secondary)]">
              ntfy
            </code>{" "}
            push.
          </p>

          <form
            onSubmit={handleRun}
            className="mt-3.5 flex flex-wrap items-center gap-2.5"
          >
            <select
              aria-label="Batch project scope"
              value={projectId}
              onChange={(e) => setProjectId(e.target.value)}
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-secondary)]"
            >
              <option value="">All focused &amp; eligible workspaces</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>

            <label className="flex items-center gap-2 text-ui-12 text-[var(--ink-body)]">
              Max tasks
              <select
                aria-label="Batch max tasks"
                value={maxTasks}
                onChange={(e) => setMaxTasks(Number(e.target.value))}
                className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-secondary)]"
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
              className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-40"
            >
              {runningBatch ? "Running batch..." : "Run Autonomous Batch"}
            </button>
          </form>

          {lastBatch && (
            <div className="mt-3.5 space-y-1.5 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3 text-ui-12">
              <p className="font-medium text-[var(--green)]">
                Batch result: {lastBatch.attempted} attempted ·{" "}
                {lastBatch.closed} closed green · {lastBatch.blocked} escalated
                {lastBatch.notified ? " · ntfy sent" : ""}
              </p>
              <ul className="space-y-1 text-[var(--ink-body)]">
                {lastBatch.outcomes.map((o) => (
                  <li key={o.task_id}>
                    <strong className="text-[var(--ink-primary)]">
                      {o.task_title}
                    </strong>{" "}
                    —{" "}
                    {o.verdict
                      ? gateVerdictLabel(o.verdict)
                      : sessionStatusLabel(o.session_status)}{" "}
                    ({o.attempts} attempt
                    {o.attempts === 1 ? "" : "s"})
                  </li>
                ))}
              </ul>
              {lastBatch.stopped_reason && (
                <p className="text-[var(--amber)]">
                  Stopped early: {lastBatch.stopped_reason}
                </p>
              )}
            </div>
          )}
        </section>

        <section className="grid gap-3 sm:grid-cols-3">
          <div className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4">
            <p className="text-ui-11 uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              Verified Runs
            </p>
            <p className="kleiber-mono mt-1 text-2xl font-semibold text-[var(--ink-primary)]">
              {overview?.total_runs ?? 0}
            </p>
          </div>
          <div className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4">
            <p className="text-ui-11 uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              First-Try Gate Pass Rate
            </p>
            <p className="kleiber-mono mt-1 text-2xl font-semibold text-[var(--green)]">
              {overview?.pass_rate_pct ?? 0}%
            </p>
          </div>
          <div className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4">
            <p className="text-ui-11 uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              Zero-Bloat MCP Tokens Saved
            </p>
            <p className="kleiber-mono mt-1 text-2xl font-semibold text-[var(--amber)]">
              ~{(overview?.total_mcp_tokens_saved ?? 0).toLocaleString()}
            </p>
          </div>
        </section>

        <section className="grid gap-4 lg:grid-cols-2">
          <article className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4">
            <h2 className="text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              Performance by Provider &amp; Model
            </h2>
            {byModel.length === 0 ? (
              <p className="mt-3 text-ui-12 text-[var(--ink-muted)]">
                Verify sessions with .gate to collect per-model pass rates.
              </p>
            ) : (
              <ul className="mt-3 space-y-2">
                {byModel.map((row) => (
                  <li
                    key={`${row.provider_id}-${row.model}-${row.complexity}`}
                    className="flex items-center justify-between gap-2 rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2.5 text-ui-12"
                  >
                    <div>
                      <p className="font-medium text-[var(--ink-primary)]">
                        {row.provider_name} ·{" "}
                        <code className="kleiber-mono text-ui-11 text-[var(--ink-body)]">
                          {row.model}
                        </code>
                      </p>
                      <p className="text-ui-11 text-[var(--ink-muted)]">
                        {complexityLabel(row.complexity)} · {row.total_runs}{" "}
                        runs · avg {row.avg_duration_secs}s
                      </p>
                    </div>
                    <span className="kleiber-mono rounded-[4px] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-11 text-[var(--green)]">
                      {row.pass_rate_pct}% green
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </article>

          <article className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4">
            <h2 className="text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              Self-Improvement Proposals ({proposals.length})
            </h2>
            {proposals.length === 0 ? (
              <p className="mt-3 text-ui-12 text-[var(--ink-muted)]">
                No routing or MEMORY.md guardrail proposals pending.
              </p>
            ) : (
              <ul className="mt-3 space-y-2.5">
                {proposals.map((prop) => (
                  <li
                    key={prop.id}
                    className="space-y-2 rounded-[8px] border border-[var(--border)] border-l-2 border-l-[var(--purple)] bg-[var(--bg-card)] p-3 text-ui-12"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-semibold text-[var(--ink-primary)]">
                        {prop.title}
                      </span>
                      <span className="kleiber-mono rounded-[4px] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10 text-[var(--ink-body)]">
                        {proposalKindLabel(prop.kind)} ·{" "}
                        {proposalStatusLabel(prop.status)}
                      </span>
                    </div>
                    <p className="text-[var(--ink-body)]">{prop.rationale}</p>
                    <p className="text-[var(--ink-secondary)]">
                      {prop.suggested_change}
                    </p>
                    {prop.status === "pending" && (
                      <div className="flex gap-2">
                        <button
                          type="button"
                          onClick={() => onDecideProposal(prop.id, true)}
                          className="h-[26px] rounded-[5px] bg-[var(--btn-primary-bg)] px-2.5 text-ui-11h font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
                        >
                          Approve
                        </button>
                        <button
                          type="button"
                          onClick={() => onDecideProposal(prop.id, false)}
                          className="h-[26px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-2.5 text-ui-11h text-[var(--ink-secondary)] hover:border-[var(--border-hover)]"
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
