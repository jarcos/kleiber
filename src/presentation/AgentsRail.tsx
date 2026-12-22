import type { TaskRowPresentation } from "../domain/conductorStage";
import { railInitial } from "../domain/layout";

interface AgentsRailProps {
  rows: TaskRowPresentation[];
  activeTaskId: string | null;
  onSelectTask: (taskId: string) => void;
  onExpand: () => void;
  onOpenNewTask: () => void;
}

const TONE_DOT: Record<TaskRowPresentation["tone"], string> = {
  blocked: "bg-[var(--amber)]",
  error: "bg-[var(--red)]",
  quota: "bg-[var(--ink-muted)]",
  running: "bg-[var(--blue)]",
  verified: "bg-[var(--green)]",
  ready: "bg-[var(--ink-ghost)]",
};

const RAIL_BUTTON =
  "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[6px] border border-[var(--border)] bg-[var(--bg-btn)] text-ui-12 text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]";

/** Collapsed agents column: one avatar per task/session with a status dot. */
export function AgentsRail({
  rows,
  activeTaskId,
  onSelectTask,
  onExpand,
  onOpenNewTask,
}: AgentsRailProps) {
  return (
    <section
      aria-label="Agents (collapsed)"
      className="flex h-full min-h-0 min-w-0 flex-col items-center gap-2 overflow-hidden border-r border-[var(--border)] bg-[var(--bg-window)] px-2 py-3.5 select-none"
    >
      <button
        type="button"
        aria-label="Expand agents column"
        title="Expand agents column"
        onClick={onExpand}
        className={RAIL_BUTTON}
      >
        »
      </button>
      <button
        type="button"
        aria-label="New Task"
        title="New Fresh-Context Task"
        onClick={onOpenNewTask}
        className={RAIL_BUTTON}
      >
        +
      </button>

      <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-1 overflow-y-auto py-1">
        {rows.map((row) => {
          const active = row.task.id === activeTaskId;
          const description = `${row.task.title} — ${row.statusLabel}`;
          return (
            <button
              key={row.task.id}
              type="button"
              aria-label={description}
              aria-current={active ? "true" : undefined}
              title={description}
              onClick={() => onSelectTask(row.task.id)}
              className={`relative inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full border text-ui-12 font-semibold transition ${
                active
                  ? "border-[var(--border-hover)] bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                  : "border-[var(--border)] bg-[var(--bg-btn)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
              }`}
            >
              {railInitial(row.task.title)}
              <span
                aria-hidden="true"
                data-testid="agent-status-dot"
                className={`absolute -bottom-px -right-px h-[9px] w-[9px] rounded-full border-2 border-[var(--bg-window)] ${TONE_DOT[row.tone]}`}
              />
            </button>
          );
        })}
      </div>
    </section>
  );
}
