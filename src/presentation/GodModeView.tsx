import { useEffect, useMemo, useState, type FormEvent } from "react";
import {
  buildGodModeIndicator,
  buildGodModeSlotSummary,
  filterInputRequests,
  formatElapsed,
  formatWaitingQuestion,
  manualActivityLabel,
  needsInputLabel,
  partitionProjectsForGodMode,
  type GodModeOverview,
  type InputRequest,
  type ManualSessionActivity,
  type NeedsInputFilter,
} from "../domain/godMode";
import type { Project, Task } from "../domain/portfolio";
import type { SessionLogEntry } from "../domain/session";
import { parseSessionLogEntries } from "../domain/sessionLogs";

interface GodModeViewProps {
  overview: GodModeOverview | null;
  projects: Project[];
  tasks?: Task[];
  onToggle: (enabled: boolean) => Promise<void>;
  onStopAll: () => Promise<void>;
  onChangeLimit: (limit: number) => Promise<void>;
  onAnswer: (requestId: string, answer: string) => Promise<void>;
  onToggleProjectExcluded: (projectId: string, excluded: boolean) => Promise<void>;
  onOpenTask: (projectId: string, taskId: string) => void;
  onVerifyManualSession?: (sessionId: string) => Promise<void>;
  onMarkTaskDone?: (taskId: string) => Promise<void>;
  onSuspendManualSession?: (sessionId: string) => Promise<void>;
  onSuspendAllIdle?: () => Promise<void>;
  onRequeueExhausted?: () => Promise<void>;
  onReadSessionLogs?: (sessionId: string) => Promise<SessionLogEntry[]>;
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

const FILTER_OPTIONS: { id: NeedsInputFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "decision", label: "Decisions" },
  { id: "gate", label: "Gate failed" },
  { id: "quota", label: "Quota" },
];

const SECTION =
  "rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4";
const SECTION_TITLE =
  "text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]";
const BUTTON =
  "h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-40";
const MINI_BUTTON =
  "h-[26px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 text-ui-11 font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-40";

function WaitingCard({
  request,
  taskTitle,
  projectName,
  hasLiveTerminal,
  onOpenTask,
  onAnswer,
  onMarkDone,
}: {
  request: InputRequest;
  taskTitle: string | null;
  projectName: string;
  hasLiveTerminal: boolean;
  onOpenTask: (projectId: string, taskId: string) => void;
  onAnswer: (requestId: string, answer: string) => Promise<void>;
  onMarkDone?: (taskId: string) => Promise<void>;
}) {
  const [answer, setAnswer] = useState("");
  const [expanded, setExpanded] = useState(false);
  const formatted = useMemo(
    () => formatWaitingQuestion(request.question),
    [request.question],
  );

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!answer.trim()) return;
    await onAnswer(request.id, answer.trim());
    setAnswer("");
  }

  return (
    <li className="border-t border-[var(--border)] pt-3 first:border-t-0 first:pt-0">
      <p className="text-[var(--ink-primary)]">
        <span className="text-[var(--amber)]">
          {needsInputLabel(request.kind)}
        </span>{" "}
        · {projectName} ·{" "}
        <button
          type="button"
          onClick={() => onOpenTask(request.project_id, request.task_id)}
          className="font-medium text-[var(--blue)] hover:underline"
        >
          {taskTitle ?? request.task_id}
        </button>
        {taskTitle && taskTitle !== request.task_id && (
          <span className="kleiber-mono ml-1.5 text-ui-10h text-[var(--ink-muted)]">
            {request.task_id}
          </span>
        )}
      </p>
      <p className="text-[var(--ink-body)]">{request.reason}</p>
      <p className="mt-1 whitespace-pre-wrap font-medium text-[var(--ink-secondary)]">
        {expanded ? formatted.full : formatted.preview}
      </p>
      {formatted.truncated && (
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          className="mt-1 text-ui-11 text-[var(--blue)] hover:underline"
        >
          {expanded ? "Show less" : "Expand error"}
        </button>
      )}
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
    </li>
  );
}

export function GodModeView({
  overview,
  projects,
  tasks = [],
  onToggle,
  onStopAll,
  onChangeLimit,
  onAnswer,
  onToggleProjectExcluded,
  onOpenTask,
  onVerifyManualSession,
  onMarkTaskDone,
  onSuspendManualSession,
  onSuspendAllIdle,
  onRequeueExhausted,
  onReadSessionLogs,
}: GodModeViewProps) {
  const [waitingFilter, setWaitingFilter] = useState<NeedsInputFilter>("all");
  const [nowUnix, setNowUnix] = useState(() => Math.floor(Date.now() / 1000));
  const [inspectedSession, setInspectedSession] = useState<{
    sessionId: string;
    taskTitle: string;
    entries: SessionLogEntry[];
  } | null>(null);
  const [showExcludedProjects, setShowExcludedProjects] = useState(false);

  const snapshot = overview?.snapshot ?? null;
  const indicator = buildGodModeIndicator(snapshot);
  const slotSummary = buildGodModeSlotSummary(overview);
  const enabled = snapshot?.enabled ?? false;
  const running = overview?.running ?? [];
  const manualSessions = overview?.manual_sessions ?? [];
  const idleManualCount = manualSessions.filter((m) => !m.occupies_slot).length;
  const liveManualTaskIds = new Set(manualSessions.map((m) => m.task_id));
  const queued = overview?.queued ?? [];
  const waiting = overview?.waiting ?? [];
  const exhaustedCount = waiting.filter(
    (r) => r.kind === "providers_exhausted",
  ).length;
  const filteredWaiting = useMemo(
    () => filterInputRequests(waiting, waitingFilter),
    [waiting, waitingFilter],
  );
  const projectRows = partitionProjectsForGodMode(
    projects,
    overview?.excluded_project_ids ?? [],
  );
  const optedInRows = projectRows.filter((r) => !r.excluded);
  const excludedRows = projectRows.filter((r) => r.excluded);
  const collapseExcluded = excludedRows.length > 4 && !showExcludedProjects;

  const projectName = (id: string) =>
    projects.find((p) => p.id === id)?.name ?? id;
  const taskTitle = (id: string) =>
    tasks.find((t) => t.id === id)?.title ?? null;

  useEffect(() => {
    if (running.length === 0) return;
    const timer = window.setInterval(() => {
      setNowUnix(Math.floor(Date.now() / 1000));
    }, 5_000);
    return () => window.clearInterval(timer);
  }, [running.length]);

  const inspectedParsed = useMemo(
    () =>
      inspectedSession
        ? parseSessionLogEntries(inspectedSession.entries)
        : null,
    [inspectedSession],
  );

  async function inspectLiveLog(sessionId: string, title: string) {
    if (!onReadSessionLogs) return;
    if (inspectedSession?.sessionId === sessionId) {
      setInspectedSession(null);
      return;
    }
    const entries = await onReadSessionLogs(sessionId);
    setInspectedSession({ sessionId, taskTitle: title, entries });
  }

  async function refreshInspectedLog() {
    if (!onReadSessionLogs || !inspectedSession) return;
    const entries = await onReadSessionLogs(inspectedSession.sessionId);
    setInspectedSession({ ...inspectedSession, entries });
  }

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
            <ul className="mt-2 space-y-2 text-ui-12">
              {running.map((row) => (
                <li
                  key={row.task.task_id}
                  className="flex flex-col gap-1 border-t border-[var(--border)] pt-2 first:border-t-0 first:pt-0"
                >
                  <div className="flex items-center justify-between gap-3">
                    <span className="min-w-0 truncate text-[var(--ink-primary)]">
                      {row.task.task_title}
                      <span className="text-[var(--ink-muted)]">
                        {" "}
                        · {projectName(row.task.project_id)} ·{" "}
                        {row.task.provider_name} ({row.task.model})
                        {row.task.cancelled ? " · stopping" : ""}
                      </span>
                      <span className="kleiber-mono ml-2 text-ui-10h text-[var(--green)]">
                        {formatElapsed(row.task.started_at_unix, nowUnix)}
                      </span>
                    </span>
                    <div className="flex shrink-0 items-center gap-2">
                      {onReadSessionLogs && row.task.session_id && (
                        <button
                          type="button"
                          onClick={() =>
                            void inspectLiveLog(
                              row.task.session_id!,
                              row.task.task_title,
                            )
                          }
                          className={MINI_BUTTON}
                        >
                          {inspectedSession?.sessionId === row.task.session_id
                            ? "Hide live log"
                            : "Live log"}
                        </button>
                      )}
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
                    </div>
                  </div>
                  {row.last_activity && (
                    <p className="kleiber-mono truncate text-ui-11 text-[var(--ink-muted)]">
                      {row.last_activity}
                    </p>
                  )}
                </li>
              ))}
            </ul>
          )}

          {inspectedSession && inspectedParsed && (
            <div
              role="region"
              aria-label="Live session log"
              className="mt-3 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3"
            >
              <div className="flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-2">
                <span className="text-ui-11h font-medium text-[var(--ink-primary)]">
                  Live log · {inspectedSession.taskTitle}
                </span>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => void refreshInspectedLog()}
                    className={MINI_BUTTON}
                  >
                    Refresh
                  </button>
                  <button
                    type="button"
                    onClick={() => setInspectedSession(null)}
                    className={MINI_BUTTON}
                  >
                    Close
                  </button>
                </div>
              </div>
              <div className="mt-2 max-h-56 space-y-1.5 overflow-y-auto text-ui-11">
                {inspectedParsed.items.length === 0 ? (
                  <p className="text-[var(--ink-muted)]">
                    No log entries recorded yet.
                  </p>
                ) : (
                  inspectedParsed.items.slice(-20).map((item, idx) => (
                    <div
                      key={`${item.timestamp}-${idx}`}
                      className={
                        item.kind === "message"
                          ? "whitespace-pre-wrap text-[var(--ink-primary)]"
                          : "kleiber-mono text-[var(--ink-muted)]"
                      }
                    >
                      {item.kind === "command"
                        ? `Ran ${item.label}${item.exitCode !== null ? ` · exit ${item.exitCode}` : ""}`
                        : item.text}
                    </div>
                  ))
                )}
              </div>
            </div>
          )}
        </section>

        {manualSessions.length > 0 && (
          <section className={SECTION} aria-label="Open manual sessions">
            <div className="flex items-center justify-between gap-2">
              <p className={SECTION_TITLE}>
                Manual sessions ({manualSessions.length})
              </p>
              {onSuspendAllIdle && idleManualCount > 0 && (
                <button
                  type="button"
                  onClick={() => void onSuspendAllIdle()}
                  className={MINI_BUTTON}
                >
                  Suspend all idle ({idleManualCount})
                </button>
              )}
            </div>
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
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className={SECTION_TITLE}>Needs input ({waiting.length})</p>
            {waiting.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5">
                <div
                  role="group"
                  aria-label="Filter waiting tasks"
                  className="inline-flex rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] p-0.5"
                >
                  {FILTER_OPTIONS.map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => setWaitingFilter(opt.id)}
                      className={`rounded-[3px] px-2 py-0.5 text-ui-11 transition ${
                        waitingFilter === opt.id
                          ? "bg-[var(--bg-active-row)] font-medium text-[var(--ink-primary)]"
                          : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
                      }`}
                    >
                      {opt.label}
                    </button>
                  ))}
                </div>
                {onRequeueExhausted && exhaustedCount > 0 && (
                  <button
                    type="button"
                    onClick={() => void onRequeueExhausted()}
                    className={MINI_BUTTON}
                  >
                    Re-queue all exhausted ({exhaustedCount})
                  </button>
                )}
              </div>
            )}
          </div>
          {waiting.length === 0 ? (
            <p className="mt-2 text-ui-12 text-[var(--ink-muted)]">
              No questions pending.
            </p>
          ) : filteredWaiting.length === 0 ? (
            <p className="mt-2 text-ui-12 text-[var(--ink-muted)]">
              No pending items match this filter.
            </p>
          ) : (
            <ul className="mt-2 space-y-3 text-ui-12">
              {filteredWaiting.map((request) => (
                <WaitingCard
                  key={request.id}
                  request={request}
                  taskTitle={taskTitle(request.task_id)}
                  projectName={projectName(request.project_id)}
                  hasLiveTerminal={liveManualTaskIds.has(request.task_id)}
                  onOpenTask={onOpenTask}
                  onAnswer={onAnswer}
                  onMarkDone={onMarkTaskDone}
                />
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
          <div className="flex items-center justify-between gap-2">
            <p className={SECTION_TITLE}>
              Projects ({optedInRows.length} opted-in · {excludedRows.length}{" "}
              excluded)
            </p>
            {excludedRows.length > 4 && (
              <button
                type="button"
                onClick={() => setShowExcludedProjects((v) => !v)}
                className={MINI_BUTTON}
              >
                {showExcludedProjects
                  ? "Hide excluded"
                  : `Show excluded (${excludedRows.length})`}
              </button>
            )}
          </div>
          <ul className="mt-2 space-y-1.5 text-ui-12">
            {optedInRows.map((row) => (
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
            {!collapseExcluded &&
              excludedRows.map((row) => (
                <li
                  key={row.project.id}
                  className="flex items-center justify-between gap-3 opacity-75"
                >
                  <span className="text-[var(--ink-secondary)]">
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
