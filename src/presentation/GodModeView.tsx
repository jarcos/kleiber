import { useState, type FormEvent } from "react";
import {
  buildGodModeIndicator,
  needsInputLabel,
  partitionProjectsForGodMode,
  type GodModeOverview,
  type InputRequest,
} from "../domain/godMode";
import type { Project } from "../domain/portfolio";

interface GodModeViewProps {
  overview: GodModeOverview | null;
  projects: Project[];
  onToggle: (enabled: boolean) => Promise<void>;
  onStopAll: () => Promise<void>;
  onChangeLimit: (limit: number) => Promise<void>;
  onAnswer: (requestId: string, answer: string) => Promise<void>;
  onToggleProjectExcluded: (projectId: string, excluded: boolean) => Promise<void>;
  onOpenTask: (projectId: string, taskId: string) => void;
}

const TONE_COLOR = {
  off: "text-[var(--ink-muted)]",
  running: "text-[var(--green)]",
  paused: "text-[var(--amber)]",
} as const;

const SECTION =
  "rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4";
const SECTION_TITLE =
  "text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]";
const BUTTON =
  "h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-40";

function AnswerForm({
  request,
  onAnswer,
}: {
  request: InputRequest;
  onAnswer: (requestId: string, answer: string) => Promise<void>;
}) {
  const [answer, setAnswer] = useState("");
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!answer.trim()) return;
    await onAnswer(request.id, answer.trim());
    setAnswer("");
  }
  return (
    <form onSubmit={submit} className="mt-2 flex gap-2">
      <input
        aria-label={`Answer for ${request.task_id}`}
        value={answer}
        onChange={(e) => setAnswer(e.target.value)}
        placeholder="Your answer; the task is re-queued with it"
        className="min-w-0 flex-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-secondary)]"
      />
      <button type="submit" disabled={!answer.trim()} className={BUTTON}>
        Answer &amp; Re-queue
      </button>
    </form>
  );
}

export function GodModeView({
  overview,
  projects,
  onToggle,
  onStopAll,
  onChangeLimit,
  onAnswer,
  onToggleProjectExcluded,
  onOpenTask,
}: GodModeViewProps) {
  const snapshot = overview?.snapshot ?? null;
  const indicator = buildGodModeIndicator(snapshot);
  const enabled = snapshot?.enabled ?? false;
  const running = overview?.running ?? [];
  const queued = overview?.queued ?? [];
  const waiting = overview?.waiting ?? [];
  const projectRows = partitionProjectsForGodMode(
    projects,
    overview?.excluded_project_ids ?? [],
  );
  const projectName = (id: string) =>
    projects.find((p) => p.id === id)?.name ?? id;

  return (
    <main className="flex h-full min-w-0 flex-col bg-[var(--bg-stage)]">
      <header className="flex h-[52px] shrink-0 items-center justify-between border-b border-[var(--border)] px-6">
        <div className="flex items-center gap-2 text-ui-13 font-medium text-[var(--ink-body)]">
          <span>Kleiber</span>
          <span>/</span>
          <strong className="font-semibold text-[var(--ink-primary)]">
            God Mode
          </strong>
          <span
            data-testid="god-mode-view-status"
            className={`kleiber-mono ml-2 text-ui-11 ${TONE_COLOR[indicator.tone]}`}
          >
            {indicator.label}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <label className="flex items-center gap-2 text-ui-12 text-[var(--ink-body)]">
            Concurrent sessions
            <select
              aria-label="God Mode concurrency limit"
              value={snapshot?.max_concurrent ?? 2}
              onChange={(e) => void onChangeLimit(Number(e.target.value))}
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2 py-1 text-ui-12 text-[var(--ink-secondary)]"
            >
              {[1, 2, 3, 4, 5, 6, 7, 8].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            onClick={() => void onStopAll()}
            disabled={!enabled && running.length === 0}
            className={`${BUTTON} text-[var(--amber)]`}
          >
            Stop All
          </button>
          <button
            type="button"
            onClick={() => void onToggle(!enabled)}
            className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
          >
            {enabled ? "Turn God Mode Off" : "Turn God Mode On"}
          </button>
        </div>
      </header>

      <div className="flex flex-1 flex-col gap-5 overflow-y-auto px-6 py-5">
        <p className="text-ui-12 text-[var(--ink-body)]">
          {indicator.detail} God Mode runs ready, unblocked tasks across
          opted-in projects without supervision. Tasks reach Done only on a
          green <code className="kleiber-mono">.gate</code>; anything else waits
          for you here. It always starts off when Kleiber launches.
        </p>

        <section className={SECTION} aria-label="Running God Mode tasks">
          <p className={SECTION_TITLE}>Running ({running.length})</p>
          {running.length === 0 ? (
            <p className="mt-2 text-ui-12 text-[var(--ink-muted)]">
              Nothing running.
            </p>
          ) : (
            <ul className="mt-2 space-y-1.5 text-ui-12">
              {running.map((row) => (
                <li
                  key={row.task.task_id}
                  className="flex items-center justify-between gap-3"
                >
                  <span className="min-w-0 truncate text-[var(--ink-primary)]">
                    {row.task.task_title}
                    <span className="text-[var(--ink-muted)]">
                      {" "}
                      · {projectName(row.task.project_id)} ·{" "}
                      {row.task.provider_name} ({row.task.model})
                      {row.task.cancelled ? " · stopping" : ""}
                    </span>
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      onOpenTask(row.task.project_id, row.task.task_id)
                    }
                    title={row.log_path ?? undefined}
                    className="shrink-0 text-ui-11 text-[var(--blue)] hover:underline"
                  >
                    Open session log
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className={SECTION} aria-label="Tasks waiting for input">
          <p className={SECTION_TITLE}>Needs input ({waiting.length})</p>
          {waiting.length === 0 ? (
            <p className="mt-2 text-ui-12 text-[var(--ink-muted)]">
              No questions pending.
            </p>
          ) : (
            <ul className="mt-2 space-y-3 text-ui-12">
              {waiting.map((request) => (
                <li key={request.id}>
                  <p className="text-[var(--ink-primary)]">
                    <span className="text-[var(--amber)]">
                      {needsInputLabel(request.kind)}
                    </span>{" "}
                    · {projectName(request.project_id)} ·{" "}
                    <button
                      type="button"
                      onClick={() =>
                        onOpenTask(request.project_id, request.task_id)
                      }
                      className="text-[var(--blue)] hover:underline"
                    >
                      {request.task_id}
                    </button>
                  </p>
                  <p className="text-[var(--ink-body)]">{request.reason}</p>
                  <p className="font-medium text-[var(--ink-secondary)]">
                    {request.question}
                  </p>
                  <AnswerForm request={request} onAnswer={onAnswer} />
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className={SECTION} aria-label="Queued God Mode tasks">
          <p className={SECTION_TITLE}>Queued ({queued.length})</p>
          {queued.length === 0 ? (
            <p className="mt-2 text-ui-12 text-[var(--ink-muted)]">
              No eligible tasks.
            </p>
          ) : (
            <ol className="mt-2 space-y-1 text-ui-12 text-[var(--ink-body)]">
              {queued.map((c) => (
                <li key={c.task_id}>
                  <span className="text-[var(--ink-primary)]">{c.title}</span>{" "}
                  · {projectName(c.project_id)} · {c.priority}
                </li>
              ))}
            </ol>
          )}
        </section>

        <section className={SECTION} aria-label="God Mode projects">
          <p className={SECTION_TITLE}>Projects</p>
          <ul className="mt-2 space-y-1.5 text-ui-12">
            {projectRows.map((row) => (
              <li
                key={row.project.id}
                className="flex items-center justify-between gap-3"
              >
                <span className="text-[var(--ink-primary)]">
                  {row.project.name}
                  {!row.autoCompletes && (
                    <span className="text-[var(--ink-muted)]">
                      {" "}
                      · results go to human review
                    </span>
                  )}
                </span>
                <label className="flex items-center gap-2 text-[var(--ink-body)]">
                  <input
                    type="checkbox"
                    aria-label={`Exclude ${row.project.name} from God Mode`}
                    checked={row.excluded}
                    onChange={(e) =>
                      void onToggleProjectExcluded(
                        row.project.id,
                        e.target.checked,
                      )
                    }
                  />
                  Exclude from God Mode
                </label>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </main>
  );
}
