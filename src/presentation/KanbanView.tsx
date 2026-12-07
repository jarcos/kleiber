import { useState, type FormEvent } from "react";
import {
  groupTasksByColumn,
  KANBAN_COLUMNS,
  priorityLabel,
  type ImportFormat,
  type KanbanStatus,
  type NewTaskInput,
  type Project,
  type Task,
  type TaskPriority,
} from "../domain/portfolio";
import type { TaskComplexity } from "../domain/health";

interface KanbanViewProps {
  projects: Project[];
  tasks: Task[];
  projectFilter: string;
  prioritizedOnly: boolean;
  onChangeProjectFilter: (projectId: string) => void;
  onChangePrioritizedOnly: (enabled: boolean) => void;
  onCreateTask: (input: NewTaskInput) => Promise<void>;
  onMoveTask: (taskId: string, status: KanbanStatus) => Promise<void>;
  onBlockTask: (taskId: string, reason: string) => Promise<void>;
  onUnblockTask: (taskId: string) => Promise<void>;
  onStartTask: (taskId: string) => Promise<void>;
  onImportTasks: (
    projectId: string,
    filePath: string,
    format: ImportFormat,
  ) => Promise<void>;
}

export function KanbanView({
  projects,
  tasks,
  projectFilter,
  prioritizedOnly,
  onChangeProjectFilter,
  onChangePrioritizedOnly,
  onCreateTask,
  onMoveTask,
  onBlockTask,
  onUnblockTask,
  onStartTask,
  onImportTasks,
}: KanbanViewProps) {
  const [title, setTitle] = useState("");
  const [newTaskProjectId, setNewTaskProjectId] = useState(
    projects[0]?.id ?? "",
  );
  const [priority, setPriority] = useState<TaskPriority>("medium");
  const [complexity, setComplexity] = useState<TaskComplexity>("standard");
  const [importPath, setImportPath] = useState("");
  const [importFormat, setImportFormat] =
    useState<ImportFormat>("features_json");

  const activeProjectId = newTaskProjectId || projects[0]?.id || "";
  const columns = groupTasksByColumn(tasks);
  const projectNames = new Map(projects.map((p) => [p.id, p.name]));

  async function handleCreate(event: FormEvent) {
    event.preventDefault();
    if (!title.trim() || !activeProjectId) return;
    await onCreateTask({
      id: `t-${Date.now()}`,
      project_id: activeProjectId,
      external_code: null,
      title: title.trim(),
      description: "",
      status: "todo",
      priority,
      complexity,
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    });
    setTitle("");
  }

  async function handleImport(event: FormEvent) {
    event.preventDefault();
    if (!importPath.trim() || !activeProjectId) return;
    await onImportTasks(activeProjectId, importPath.trim(), importFormat);
    setImportPath("");
  }

  return (
    <div className="space-y-5">
      <section className="flex flex-wrap items-center gap-3 rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
        <label className="flex items-center gap-2 text-xs text-stone-300">
          <span>Project:</span>
          <select
            aria-label="Filter by project"
            value={projectFilter}
            onChange={(e) => onChangeProjectFilter(e.target.value)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="">All projects</option>
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>

        <label className="flex items-center gap-2 text-xs text-stone-300">
          <input
            type="checkbox"
            checked={prioritizedOnly}
            onChange={(e) => onChangePrioritizedOnly(e.target.checked)}
            className="rounded border-stone-700 bg-stone-950 accent-amber-500"
          />
          Prioritized projects only
        </label>
      </section>

      <section className="grid gap-4 lg:grid-cols-2">
        <form
          onSubmit={handleCreate}
          className="flex flex-wrap items-end gap-2 rounded-2xl border border-stone-800 bg-stone-900/70 p-4"
        >
          <div className="min-w-48 flex-1">
            <label className="block text-xs text-stone-400">
              New task
              <input
                type="text"
                placeholder="Task title..."
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                className="mt-1 w-full rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
              />
            </label>
          </div>
          <select
            aria-label="New task project"
            value={activeProjectId}
            onChange={(e) => setNewTaskProjectId(e.target.value)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <select
            aria-label="Priority"
            value={priority}
            onChange={(e) => setPriority(e.target.value as TaskPriority)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="high">High</option>
            <option value="medium">Medium</option>
            <option value="low">Low</option>
          </select>
          <select
            aria-label="Complexity"
            value={complexity}
            onChange={(e) => setComplexity(e.target.value as TaskComplexity)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="light">Light</option>
            <option value="standard">Standard</option>
            <option value="deep">Deep</option>
          </select>
          <button
            type="submit"
            disabled={!activeProjectId}
            className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400 disabled:opacity-40"
          >
            Add
          </button>
        </form>

        <form
          onSubmit={handleImport}
          className="flex flex-wrap items-end gap-2 rounded-2xl border border-stone-800 bg-stone-900/70 p-4"
        >
          <div className="min-w-44 flex-1">
            <label className="block text-xs text-stone-400">
              One-shot import (file path)
              <input
                type="text"
                placeholder="~/Projects/demo/FEATURES.json"
                value={importPath}
                onChange={(e) => setImportPath(e.target.value)}
                className="mt-1 w-full rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
              />
            </label>
          </div>
          <select
            aria-label="Import format"
            value={importFormat}
            onChange={(e) => setImportFormat(e.target.value as ImportFormat)}
            className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
          >
            <option value="features_json">FEATURES.json</option>
            <option value="markdown_kanban">Markdown Board</option>
          </select>
          <button
            type="submit"
            disabled={!activeProjectId}
            className="rounded-lg bg-stone-800 px-3 py-1.5 text-xs font-medium text-stone-100 hover:bg-stone-700 disabled:opacity-40"
          >
            Import
          </button>
        </form>
      </section>

      <section className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
        {KANBAN_COLUMNS.map((col) => {
          const items = columns[col.status];
          return (
            <div
              key={col.status}
              className="flex flex-col rounded-2xl border border-stone-800 bg-stone-900/50 p-3"
            >
              <header className="mb-3 flex items-center justify-between px-1">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-stone-300">
                  {col.title}
                </h3>
                <span className="rounded-full bg-stone-800 px-2 py-0.5 text-xs text-stone-400">
                  {items.length}
                </span>
              </header>

              <div className="space-y-2">
                {items.map((task) => (
                  <article
                    key={task.id}
                    className="rounded-xl border border-stone-800 bg-stone-950/80 p-3 text-xs"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <p className="font-medium text-stone-100">
                        {task.external_code && (
                          <span className="mr-1.5 rounded bg-stone-800 px-1.5 py-0.5 font-mono text-[10px] text-amber-300">
                            {task.external_code}
                          </span>
                        )}
                        {task.title}
                      </p>
                      <span className="shrink-0 text-[10px] text-stone-400">
                        {priorityLabel(task.priority)}
                      </span>
                    </div>

                    <p className="mt-1 text-[11px] text-stone-500">
                      {projectNames.get(task.project_id) ?? task.project_id}
                    </p>

                    {task.blocked_by && (
                      <p className="mt-2 rounded bg-rose-950/60 px-2 py-1 text-[11px] text-rose-200">
                        {task.blocked_by}
                      </p>
                    )}

                    <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                      <select
                        aria-label={`Status of ${task.title}`}
                        value={task.status}
                        onChange={(e) =>
                          onMoveTask(task.id, e.target.value as KanbanStatus)
                        }
                        className="rounded border border-stone-700 bg-stone-900 px-1.5 py-0.5 text-[11px] text-stone-200"
                      >
                        {KANBAN_COLUMNS.map((c) => (
                          <option key={c.status} value={c.status}>
                            {c.title}
                          </option>
                        ))}
                      </select>

                      {task.status !== "done" && (
                        <button
                          type="button"
                          onClick={() => onStartTask(task.id)}
                          className="rounded bg-amber-500/20 px-2 py-0.5 text-[11px] font-medium text-amber-200 hover:bg-amber-500/30"
                        >
                          Start
                        </button>
                      )}

                      {task.blocked_by ? (
                        <button
                          type="button"
                          onClick={() => onUnblockTask(task.id)}
                          className="rounded bg-emerald-900/60 px-2 py-0.5 text-[11px] text-emerald-200 hover:bg-emerald-800/70"
                        >
                          Unblock
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() =>
                            onBlockTask(task.id, "Requires human decision")
                          }
                          className="rounded bg-stone-800 px-2 py-0.5 text-[11px] text-stone-300 hover:bg-stone-700"
                        >
                          Block
                        </button>
                      )}
                    </div>
                  </article>
                ))}
              </div>
            </div>
          );
        })}
      </section>
    </div>
  );
}
