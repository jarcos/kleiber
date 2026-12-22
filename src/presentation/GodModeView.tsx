import { useState, type FormEvent } from "react";
import {
  buildGodModeIndicator,
  buildGodModeSlotSummary,
  manualActivityLabel,
  needsInputLabel,
  partitionProjectsForGodMode,
  type GodModeOverview,
  type InputRequest,
  type ManualSessionActivity,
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
  onVerifyManualSession?: (sessionId: string) => Promise<void>;
  onMarkTaskDone?: (taskId: string) => Promise<void>;
  onSuspendManualSession?: (sessionId: string) => Promise<void>;
}

const TONE_COLOR = {
  off: "text-[var(--ink-muted)]",
  running: "text-[var(--green)]",
  paused: "text-[var(--amber)]",
} as const;

const MANUAL_ACTIVITY_TONE: Record<ManualSessionActivity, string> = {
  working: "text-[var(--green)]",
  waiting_for_input: "text-[var(--amber)]",
  idle_at_prompt: "text-[var(--ink-muted)]",
};

const SECTION =
  "rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4";
const SECTION_TITLE =
  "text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]";
const BUTTON =
  "h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-40";
const MINI_BUTTON =
  "h-[26px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 text-ui-11 font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-40";

function AnswerForm({
  request,
  hasLiveTerminal,
  onAnswer,
  onMarkDone,
}: {
  request: InputRequest;
  hasLiveTerminal: boolean;
  onAnswer: (requestId: string, answer: string) => Promise<void>;
  onMarkDone?: (taskId: string) => Promise<void>;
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
        placeholder={
          hasLiveTerminal
            ? "Reply directly to the live terminal"
            : "Your answer; the task is re-queued with it"
        }
        className="min-w-0 flex-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-secondary)]"
      />
      <button type="submit" disabled={!answer.trim()} className={BUTTON}>
        {hasLiveTerminal ? "Answer & Send" : "Answer & Re-queue"}
      </button>
      {onMarkDone && (
        <button
          type="button"
          onClick={() => void onMarkDone(request.task_id)}
          className={BUTTON}
        >
          Mark Done
        </button>
      )}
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
  onVerifyManualSession,
  onMarkTaskDone,
  onSuspendManualSession,
}: GodModeViewProps) {
  const snapshot = overview?.snapshot ?? null;
  const indicator = buildGodModeIndicator(snapshot);
  const slotSummary = buildGodModeSlotSummary(overview);
  const enabled = snapshot?.enabled ?? false;
  const running = overview?.running ?? [];
  const manualSessions = overview?.manual_sessions ?? [];
  const liveManualTaskIds = new Set(manualSessions.map((m) => m.task_id));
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
          {indicator.detail}
          {slotSummary ? ` ${slotSummary}` : ""} God Mode runs ready, unblocked
          tasks across opted-in projects without supervision and supervises idle
          manual terminals. Tasks reach Done only on a green{" "}
          <code className="kleiber-mono">.gate</code>; anything else waits for
          you here. It always starts off when Kleiber launches.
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

        {manualSessions.length > 0 && (
          <section className={SECTION} aria-label="Open manual sessions">
            <p className={SECTION_TITLE}>
              Manual sessions ({manualSessions.length})
            </p>
            <ul className="mt-2 space-y-2.5 text-ui-12">
              {manualSessions.map((row) => (
                <li
                  key={row.session_id}
                  className="flex flex-col gap-1.5 border-t border-[var(--border)] pt-2.5 first:border-t-0 first:pt-0"
                >
                  <div className="flex items-center justify-between gap-3">
                    <div className="min-w-0 truncate">
                      <button
                        type="button"
                        onClick={() => onOpenTask(row.project_id, row.task_id)}
                        className="font-medium text-[var(--ink-primary)] hover:underline"
                      >
                        {row.task_title}
                      </button>
                      <span className="text-[var(--ink-muted)]">
                        {" "}
                        · {projectName(row.project_id)} · {row.provider_name} (
                        {row.model})
                      </span>
                      <span
                        className={`kleiber-mono ml-2 text-ui-11 ${MANUAL_ACTIVITY_TONE[row.activity]}`}
                      >
                        {manualActivityLabel(row.activity)}
                      </span>
                      <span className="kleiber-mono ml-1.5 text-ui-10h text-[var(--ink-muted)]">
                        · {row.occupies_slot ? "uses slot" : "idle · free"}
                      </span>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      {onVerifyManualSession && (
                        <button
                          type="button"
                          onClick={() =>
                            void onVerifyManualSession(row.session_id)
                          }
                          className={MINI_BUTTON}
                        >
                          Run .gate
                        </button>
                      )}
                      {onMarkTaskDone && (
                        <button
                          type="button"
                          onClick={() => void onMarkTaskDone(row.task_id)}
                          className={MINI_BUTTON}
                        >
                          Mark Done
                        </button>
                      )}
                      {onSuspendManualSession && (
                        <button
                          type="button"
                          title="Close terminal and keep the task open for Resume"
                          onClick={() =>
                            void onSuspendManualSession(row.session_id)
                          }
                          className={MINI_BUTTON}
                        >
                          Suspend
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => onOpenTask(row.project_id, row.task_id)}
                        className="shrink-0 px-1.5 text-ui-11 text-[var(--blue)] hover:underline"
                      >
                        Open
                      </button>
                    </div>
                  </div>
                  {row.summary && (
                    <p className="truncate text-ui-11 text-[var(--ink-body)]">
                      {row.summary}
                    </p>
                  )}
                </li>
              ))}
            </ul>
          </section>
        )}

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
                  <p className="whitespace-pre-wrap font-medium text-[var(--ink-secondary)]">
                    {request.question}
                  </p>
                  <AnswerForm
                    request={request}
                    hasLiveTerminal={liveManualTaskIds.has(request.task_id)}
                    onAnswer={onAnswer}
                    onMarkDone={onMarkTaskDone}
                  />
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
