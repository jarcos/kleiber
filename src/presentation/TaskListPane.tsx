import { useEffect, useMemo, useRef, useState } from "react";
import type {
  TaskListTab,
  TaskRowPresentation,
} from "../domain/conductorStage";
import type { ExecutionMode } from "../domain/session";
import {
  describeEdge,
  describeMove,
  groupOf,
  groupPosition,
} from "../domain/taskOrder";
import { AgentsRail } from "./AgentsRail";

/** Pixels the pointer must travel before a press becomes a drag (keeps clicks clicks). */
const DRAG_THRESHOLD_PX = 5;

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
  /** Moves a task to `toIndex` among the tasks of its project that share its status. */
  onReorderTask: (taskId: string, toIndex: number) => void;
  onOpenNewTask: () => void;
  onOpenWorkspaceDrawer: () => void;
}

const TONE_DOT: Record<TaskRowPresentation["tone"], string> = {
  blocked: "bg-[var(--amber)]",
  error: "bg-[var(--red)]",
  quota: "bg-[var(--ink-muted)]",
  running: "bg-[var(--blue)]",
  verified: "bg-[var(--green)]",
  ready: "bg-[var(--ink-ghost)]",
};

const TONE_TEXT: Record<TaskRowPresentation["tone"], string> = {
  blocked: "text-[var(--amber)]",
  error: "text-[var(--red)]",
  quota: "text-[var(--ink-muted)]",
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
  onReorderTask,
  onOpenNewTask,
  onOpenWorkspaceDrawer,
}: TaskListPaneProps) {
  const rows = tab === "now" ? nowRows : doneRows;
  const tasks = useMemo(() => rows.map((r) => r.task), [rows]);
  const rowRefs = useRef(new Map<string, HTMLButtonElement>());
  const [announcement, setAnnouncement] = useState("");
  const [press, setPress] = useState<{
    id: string;
    x: number;
    y: number;
  } | null>(null);
  const [drag, setDrag] = useState<{ id: string; over: number } | null>(null);
  const dragRef = useRef(drag);
  dragRef.current = drag;
  const suppressClickRef = useRef(false);
  const refocusRef = useRef<string | null>(null);

  // Keeps keyboard focus on the task that just moved (the DOM node is re-inserted).
  useEffect(() => {
    const id = refocusRef.current;
    if (id) {
      refocusRef.current = null;
      rowRefs.current.get(id)?.focus();
    }
  }, [rows]);

  // Mouse drag: the row nearest the pointer, among the dragged task's own group, is the target.
  useEffect(() => {
    if (!press) return;
    const group = groupOf(tasks, press.id);
    const nearest = (clientY: number): number => {
      let best = 0;
      let bestDistance = Infinity;
      group.forEach((t, index) => {
        const rect = rowRefs.current.get(t.id)?.getBoundingClientRect();
        if (!rect) return;
        const distance = Math.abs(clientY - (rect.top + rect.bottom) / 2);
        if (distance < bestDistance) {
          best = index;
          bestDistance = distance;
        }
      });
      return best;
    };
    const finish = (commit: boolean) => {
      const current = dragRef.current;
      if (current) {
        // The click that follows a drag must not select; clear it if no click ever arrives.
        suppressClickRef.current = true;
        window.setTimeout(() => {
          suppressClickRef.current = false;
        }, 0);
      }
      setPress(null);
      setDrag(null);
      const from = groupPosition(tasks, press.id)?.index;
      if (commit && current && from !== undefined && current.over !== from) {
        onReorderTask(press.id, current.over);
      }
    };
    const onMove = (event: MouseEvent) => {
      if (
        !dragRef.current &&
        Math.hypot(event.clientX - press.x, event.clientY - press.y) <
          DRAG_THRESHOLD_PX
      ) {
        return;
      }
      setDrag({ id: press.id, over: nearest(event.clientY) });
    };
    const onUp = () => finish(true);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") finish(false);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey);
    };
  }, [press, tasks, onReorderTask]);

  function moveWithKeyboard(taskId: string, title: string, step: -1 | 1) {
    const position = groupPosition(tasks, taskId);
    if (!position) return;
    const target = position.index + step;
    if (target < 0 || target >= position.size) {
      setAnnouncement(describeEdge(title, step < 0 ? "up" : "down"));
      return;
    }
    refocusRef.current = taskId;
    onReorderTask(taskId, target);
    setAnnouncement(describeMove(title, { ...position, index: target }));
  }

  function dropMarker(taskId: string): "before" | "after" | undefined {
    if (!drag) return undefined;
    const group = groupOf(tasks, drag.id);
    const from = group.findIndex((t) => t.id === drag.id);
    const target = group[drag.over];
    if (!target || target.id !== taskId || drag.over === from) return undefined;
    return drag.over > from ? "after" : "before";
  }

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

      <p id="task-reorder-hint" className="sr-only">
        Press Alt plus Up or Down arrow to move the focused task within its
        group.
      </p>
      <div
        aria-live="polite"
        aria-atomic="true"
        data-testid="task-order-announcement"
        className="sr-only"
      >
        {announcement}
      </div>
      <div
        className={`flex flex-1 flex-col gap-1.5 overflow-y-auto px-3 pb-4 pt-1.5 ${
          drag ? "select-none" : ""
        }`}
      >
        {rows.length === 0 ? (
          <p className="px-2 py-8 text-center text-ui-12 text-[var(--ink-muted)]">
            {tab === "now"
              ? "All clear. Add a task or switch to Done."
              : "No completed tasks in this view yet."}
          </p>
        ) : (
          rows.map((row) => {
            const active = row.task.id === activeTaskId;
            const marker = dropMarker(row.task.id);
            return (
              <button
                key={row.task.id}
                ref={(node) => {
                  if (node) rowRefs.current.set(row.task.id, node);
                  else rowRefs.current.delete(row.task.id);
                }}
                type="button"
                data-drop={marker}
                data-dragging={drag?.id === row.task.id ? "true" : undefined}
                aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                aria-describedby="task-reorder-hint"
                onMouseDown={(event) => {
                  if (event.button !== 0) return;
                  setPress({
                    id: row.task.id,
                    x: event.clientX,
                    y: event.clientY,
                  });
                }}
                onKeyDown={(event) => {
                  if (
                    !event.altKey ||
                    event.metaKey ||
                    event.ctrlKey ||
                    (event.key !== "ArrowUp" && event.key !== "ArrowDown")
                  ) {
                    return;
                  }
                  event.preventDefault();
                  moveWithKeyboard(
                    row.task.id,
                    row.task.title,
                    event.key === "ArrowUp" ? -1 : 1,
                  );
                }}
                onClick={() => {
                  if (suppressClickRef.current) {
                    suppressClickRef.current = false;
                    return;
                  }
                  onSelectTask(row.task.id);
                }}
                className={`kleiber-row-animate w-full rounded-[6px] border px-3 py-2.5 text-left transition ${
                  active
                    ? "border-[var(--border)] bg-[var(--bg-active-row)]"
                    : "border-transparent bg-transparent hover:bg-[var(--bg-hover)]"
                } ${drag?.id === row.task.id ? "opacity-50" : ""} ${
                  marker === "before"
                    ? "shadow-[0_-2px_0_0_var(--blue)]"
                    : marker === "after"
                      ? "shadow-[0_2px_0_0_var(--blue)]"
                      : ""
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
