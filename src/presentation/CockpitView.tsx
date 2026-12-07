import {
  computeCockpitSummary,
  phaseLabel,
  type Project,
  type Task,
} from "../domain/portfolio";
import {
  complexityLabel,
  effortLabel,
  providerKindLabel,
  type HealthSummary,
  type ModelRecommendation,
  type TaskComplexity,
} from "../domain/health";
import type { QuotaState } from "../domain/session";

const COMPLEXITIES: TaskComplexity[] = ["light", "standard", "deep"];

interface CockpitViewProps {
  health: HealthSummary | null;
  quotas: QuotaState[];
  projects: Project[];
  tasks: Task[];
  complexity: TaskComplexity;
  recommendation: ModelRecommendation | null;
  onChangeComplexity: (level: TaskComplexity) => void;
  onResetQuota: (providerId: string) => void;
  onUnblockTask: (taskId: string) => void;
  onOpenKanban: () => void;
}

export function CockpitView({
  health,
  quotas,
  projects,
  tasks,
  complexity,
  recommendation,
  onChangeComplexity,
  onResetQuota,
  onUnblockTask,
  onOpenKanban,
}: CockpitViewProps) {
  const summary = computeCockpitSummary(projects, tasks);
  const prioritized = projects.filter((p) => p.phase === "prioritized");
  const blocked = tasks.filter((t) => t.status === "awaiting_decision");

  return (
    <div className="space-y-6">
      <section className="grid gap-3 sm:grid-cols-4">
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Prioritized Focus</p>
          <p className="mt-1 text-2xl font-semibold text-amber-300">
            {summary.prioritizedProjects} / {summary.totalProjects}
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">To Do</p>
          <p className="mt-1 text-2xl font-semibold text-stone-100">
            {summary.todo}
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Awaiting Decision</p>
          <p className="mt-1 text-2xl font-semibold text-rose-300">
            {summary.blocked}
          </p>
        </div>
        <div className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
          <p className="text-xs text-stone-400">Done</p>
          <p className="mt-1 text-2xl font-semibold text-emerald-300">
            {summary.done}
          </p>
        </div>
      </section>

      <section className="grid gap-4 lg:grid-cols-2">
        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <div className="flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
              Pending Human Decisions
            </h2>
            <button
              type="button"
              onClick={onOpenKanban}
              className="text-xs text-amber-300 hover:text-amber-200"
            >
              Open board →
            </button>
          </div>
          {blocked.length === 0 ? (
            <p className="mt-3 text-sm text-stone-400">
              No human decisions are blocking tasks right now.
            </p>
          ) : (
            <ul className="mt-3 space-y-2">
              {blocked.map((task) => (
                <li
                  key={task.id}
                  className="flex items-start justify-between gap-3 rounded-xl border border-rose-500/30 bg-rose-950/30 p-3"
                >
                  <div>
                    <p className="text-sm font-medium text-stone-100">
                      {task.title}
                    </p>
                    <p className="mt-0.5 text-xs text-rose-200">
                      {task.blocked_by}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => onUnblockTask(task.id)}
                    className="shrink-0 rounded-lg bg-stone-800 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-700"
                  >
                    Unblock
                  </button>
                </li>
              ))}
            </ul>
          )}
        </article>

        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Focused Projects ({prioritized.length})
          </h2>
          {prioritized.length === 0 ? (
            <p className="mt-3 text-sm text-stone-400">
              Mark 1 to 3 projects as Prioritized in the Portfolio tab.
            </p>
          ) : (
            <ul className="mt-3 space-y-2">
              {prioritized.map((project) => (
                <li
                  key={project.id}
                  className="flex items-center justify-between rounded-xl border border-stone-800 bg-stone-950/60 px-3 py-2.5"
                >
                  <div>
                    <p className="text-sm font-medium text-amber-100">
                      {project.name}
                    </p>
                    <p className="text-xs text-stone-500">
                      {project.relative_path}
                    </p>
                  </div>
                  <span className="rounded-full bg-amber-500/15 px-2.5 py-0.5 text-xs text-amber-300">
                    {phaseLabel(project.phase)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </article>
      </section>

      <section className="grid gap-4 sm:grid-cols-2">
        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Connected Providers &amp; Live Quotas
          </h2>
          <ul className="mt-3 space-y-3">
            {(health?.configured_providers ?? []).map((provider) => {
              const quota = quotas.find((q) => q.provider_id === provider.id);
              const pct = quota?.available_pct ?? provider.available_quota_pct;
              const barColor =
                pct <= 15
                  ? "bg-rose-500"
                  : pct <= 45
                    ? "bg-amber-400"
                    : "bg-emerald-400";
              return (
                <li
                  key={provider.id}
                  className="space-y-1.5 rounded-xl border border-stone-800 bg-stone-950/60 p-3 text-sm text-stone-200"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex items-center gap-2 font-medium">
                      <span
                        className={`h-2 w-2 rounded-full ${
                          provider.enabled ? "bg-emerald-400" : "bg-stone-600"
                        }`}
                      />
                      {provider.display_name}
                    </span>
                    <div className="flex items-center gap-2">
                      <span className="text-xs font-semibold text-amber-200">
                        {pct}%
                      </span>
                      <button
                        type="button"
                        aria-label={`Reset quota for ${provider.display_name}`}
                        onClick={() => onResetQuota(provider.id)}
                        className="rounded bg-stone-800 px-2 py-0.5 text-[11px] text-stone-300 hover:bg-stone-700"
                      >
                        Reset 100%
                      </button>
                    </div>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-stone-800">
                    <div
                      className={`h-full transition-all ${barColor}`}
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                  <div className="flex items-center justify-between text-[11px] text-stone-500">
                    <span>{providerKindLabel(provider.kind)}</span>
                    <span>
                      {quota?.sessions_launched ?? 0} launches ·{" "}
                      {quota?.rate_limit_hits ?? 0} rate-limits
                    </span>
                  </div>
                </li>
              );
            })}
          </ul>
        </article>

        <article className="rounded-2xl border border-stone-800 bg-stone-900/70 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Smart Model Router
          </h2>
          <div className="mt-3 flex gap-2">
            {COMPLEXITIES.map((level) => {
              const selected = level === complexity;
              return (
                <button
                  key={level}
                  type="button"
                  onClick={() => onChangeComplexity(level)}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                    selected
                      ? "bg-amber-500 text-stone-950"
                      : "bg-stone-800 text-stone-300 hover:bg-stone-700"
                  }`}
                >
                  {complexityLabel(level)}
                </button>
              );
            })}
          </div>
          {recommendation && (
            <div className="mt-4 rounded-xl border border-stone-800 bg-stone-950/70 p-3 text-sm">
              <p className="font-medium text-amber-200">
                {recommendation.provider_name} ·{" "}
                <code>{recommendation.model}</code>
              </p>
              <p className="mt-1 text-xs text-stone-400">
                {effortLabel(recommendation.effort)} — {recommendation.reason}
              </p>
            </div>
          )}
        </article>
      </section>
    </div>
  );
}
