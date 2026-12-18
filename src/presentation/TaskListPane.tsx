import type {
  TaskListTab,
  TaskRowPresentation,
} from "../domain/conductorStage";
import type { ExecutionMode } from "../domain/session";
import { AgentsRail } from "./AgentsRail";

interface TaskListPaneProps {
  scopeTitle: string;
  showWorkspaceTools: boolean;
  rhythm: ExecutionMode;
  tab: TaskListTab;
  nowRows: TaskRowPresentation[];
  doneRows: TaskRowPresentation[];
  activeTaskId: string | null;
  collapsed: boolean;
  onToggleCollapsed: () => void;
  onChangeRhythm: (mode: ExecutionMode) => void;
  onChangeTab: (tab: TaskListTab) => void;
  onSelectTask: (taskId: string) => void;
  onOpenNewTask: () => void;
  onOpenWorkspaceDrawer: () => void;
}

const TONE_DOT: Record<TaskRowPresentation["tone"], string> = {
  blocked: "bg-[var(--amber)]",
  running: "bg-[var(--blue)]",
  verified: "bg-[var(--green)]",
  ready: "bg-[var(--ink-ghost)]",
};

const TONE_TEXT: Record<TaskRowPresentation["tone"], string> = {
  blocked: "text-[var(--amber)]",
  running: "text-[var(--blue)]",
  verified: "text-[var(--green)]",
  ready: "text-[var(--ink-muted)]",
};

export function TaskListPane({
  scopeTitle,
  showWorkspaceTools,
  rhythm,
  tab,
  nowRows,
  doneRows,
  activeTaskId,
  collapsed,
  onToggleCollapsed,
  onChangeRhythm,
  onChangeTab,
  onSelectTask,
  onOpenNewTask,
  onOpenWorkspaceDrawer,
}: TaskListPaneProps) {
  const rows = tab === "now" ? nowRows : doneRows;

  if (collapsed) {
    return (
      <AgentsRail
        rows={nowRows}
        activeTaskId={activeTaskId}
        onSelectTask={onSelectTask}
        onExpand={onToggleCollapsed}
        onOpenNewTask={onOpenNewTask}
      />
    );
  }

  return (
    <section className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden border-r border-[var(--border)] bg-[var(--bg-window)]">
      <div className="flex h-[52px] shrink-0 items-center justify-between gap-2 border-b border-[var(--border)] px-4">
        <div className="flex min-w-0 items-center gap-2">
          <button
            type="button"
            aria-label="Collapse agents column"
            title="Collapse agents column"
            onClick={onToggleCollapsed}
            className="inline-flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] text-ui-11 text-[var(--ink-body)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
          >
            «
          </button>
          <h2 className="truncate text-ui-13h font-semibold text-[var(--ink-primary)]">
            {scopeTitle}
          </h2>
        </div>

        <div
          role="group"
          aria-label="Execution Rhythm"
          className="inline-flex shrink-0 rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-0.5"
        >
          <button
            type="button"
            onClick={() => onChangeRhythm("conductor")}
            className={`rounded-[3px] px-2 py-[3px] text-ui-11 font-medium transition ${
              rhythm === "conductor"
                ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
            }`}
          >
            Conductor
          </button>
          <button
            type="button"
            onClick={() => onChangeRhythm("orchestrator")}
            className={`rounded-[3px] px-2 py-[3px] text-ui-11 font-medium transition ${
              rhythm === "orchestrator"
                ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
            }`}
          >
            Orchestrator
          </button>
        </div>
      </div>

      <div className="flex items-center justify-between px-4 pb-1.5 pt-2.5">
        <div className="flex gap-3">
          <button
            type="button"
            onClick={() => onChangeTab("now")}
            className={`py-0.5 text-ui-12 font-medium transition ${
              tab === "now"
                ? "text-[var(--ink-primary)]"
                : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
            }`}
          >
            Now ({nowRows.length})
          </button>
          <button
            type="button"
            onClick={() => onChangeTab("done")}
            className={`py-0.5 text-ui-12 font-medium transition ${
              tab === "done"
                ? "text-[var(--ink-primary)]"
                : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
            }`}
          >
            Done ({doneRows.length})
          </button>
        </div>

        <div className="flex items-center gap-1.5">
          {showWorkspaceTools && (
            <button
              type="button"
              onClick={onOpenWorkspaceDrawer}
              title="MEMORY.md, Phase, Import & Skills"
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-1 text-ui-11 text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
            >
              Workspace
            </button>
          )}
          <button
            type="button"
            aria-label="New Task"
            title="New Fresh-Context Task"
            onClick={onOpenNewTask}
            className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] text-ui-14 text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
          >
            +
          </button>
        </div>
      </div>

      <div className="flex flex-1 flex-col gap-1.5 overflow-y-auto px-3 pb-4 pt-1.5">
        {rows.length === 0 ? (
          <p className="px-2 py-8 text-center text-ui-12 text-[var(--ink-muted)]">
            {tab === "now"
              ? "All clear. Add a task or switch to Done."
              : "No completed tasks in this view yet."}
          </p>
        ) : (
          rows.map((row) => {
            const active = row.task.id === activeTaskId;
            return (
              <button
                key={row.task.id}
                type="button"
                onClick={() => onSelectTask(row.task.id)}
                className={`kleiber-row-animate w-full rounded-[6px] border px-3 py-2.5 text-left transition ${
                  active
                    ? "border-[var(--border)] bg-[var(--bg-active-row)]"
                    : "border-transparent bg-transparent hover:bg-[var(--bg-hover)]"
                }`}
              >
                <div className="mb-1.5 flex items-start justify-between gap-2">
                  <span className="text-ui-12h font-medium leading-[1.35] text-[var(--ink-primary)]">
                    {row.task.title}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span
                    className={`inline-flex items-center gap-1.5 text-ui-11 ${TONE_TEXT[row.tone]}`}
                  >
                    <span
                      className={`h-[6px] w-[6px] rounded-full ${TONE_DOT[row.tone]}`}
                    />
                    {row.statusLabel}
                  </span>
                  <span className="kleiber-mono whitespace-nowrap rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-1.5 py-0.5 text-ui-9h text-[var(--ink-body)]">
                    {row.modelTag}
                  </span>
                </div>
              </button>
            );
          })
        )}
      </div>
    </section>
  );
}
