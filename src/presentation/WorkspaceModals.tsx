import { useState, type FormEvent } from "react";
import type { ImageDraft, ImageSourcePreview } from "../domain/attachments";
import type { ProviderProfile, TaskComplexity } from "../domain/health";
import {
  KANBAN_COLUMNS,
  phaseLabel,
  PROJECT_PHASES,
  projectKindLabel,
  type ImportFormat,
  type MemoryDocument,
  type NewTaskInput,
  type Project,
  type ProjectPhase,
  type TaskPriority,
} from "../domain/portfolio";
import type {
  TriageSessionRequest,
  TriageSessionResponse,
  TriageTurn,
} from "../domain/triage";
import type { FileDropEvent } from "../domain/terminalDrop";
import { ImageDropZone } from "./ImageDropZone";

interface NewTaskModalProps {
  projects: Project[];
  providers: ProviderProfile[];
  defaultProjectId: string;
  /** Resolves to an error message when the task could not be created. */
  onCreate: (
    input: NewTaskInput,
    attachmentPaths: string[],
  ) => Promise<string | null>;
  onSubscribeFileDrop: (
    handler: (event: FileDropEvent) => void,
  ) => Promise<() => void>;
  onPreviewImages: (paths: string[]) => Promise<ImageSourcePreview[]>;
  onPickImages: () => Promise<string[]>;
  onTriageTurn: (
    request: TriageSessionRequest,
  ) => Promise<TriageSessionResponse | null>;
  onStartScopedTask: (taskId: string) => Promise<void>;
  onClose: () => void;
}

export function NewTaskModal({
  projects,
  providers,
  defaultProjectId,
  onCreate,
  onSubscribeFileDrop,
  onPreviewImages,
  onPickImages,
  onTriageTurn,
  onStartScopedTask,
  onClose,
}: NewTaskModalProps) {
  const [entryMode, setEntryMode] = useState<"agent" | "manual">("agent");
  const [projectId, setProjectId] = useState(
    defaultProjectId || projects[0]?.id || "",
  );
  const [providerOverride, setProviderOverride] = useState("");
  const [prompt, setPrompt] = useState("");
  const [history, setHistory] = useState<TriageTurn[]>([]);
  const [scopedResult, setScopedResult] =
    useState<TriageSessionResponse | null>(null);
  const [scoping, setScoping] = useState(false);

  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [priority, setPriority] = useState<TaskPriority>("medium");
  const [complexity, setComplexity] = useState<TaskComplexity>("standard");
  const [images, setImages] = useState<ImageDraft[]>([]);
  const [agentImages, setAgentImages] = useState<ImageDraft[]>([]);
  const [createError, setCreateError] = useState<string | null>(null);

  async function handleAgentSubmit(event: FormEvent) {
    event.preventDefault();
    if (!prompt.trim() || !projectId || scoping) return;
    setScoping(true);
    try {
      const res = await onTriageTurn({
        project_id: projectId,
        existing_task_id: scopedResult?.task.id ?? null,
        user_prompt: prompt.trim(),
        history,
        provider_override: providerOverride || null,
        attachment_paths: agentImages.map((image) => image.path),
      });
      if (res) {
        setScopedResult(res);
        setHistory(res.history);
        setPrompt("");
        // Attached images now belong to the task; keep them only if attaching failed.
        if (!res.attachment_error) setAgentImages([]);
      }
    } finally {
      setScoping(false);
    }
  }

  async function handleManualSubmit(event: FormEvent) {
    event.preventDefault();
    if (!title.trim() || !projectId) return;
    const failure = await onCreate(
      {
        id: `task-${Date.now()}`,
        project_id: projectId,
        external_code: null,
        title: title.trim(),
        description: description.trim(),
        status: "todo",
        priority,
        complexity,
        verification_command: null,
        depends_on: [],
        blocked_by: null,
      },
      images.map((image) => image.path),
    );
    if (failure) {
      setCreateError(failure);
      return;
    }
    onClose();
  }

  return (
    <div
      role="dialog"
      aria-label="New Fresh-Context Task"
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/55 px-4 pt-16 overflow-y-auto"
    >
      <div className="mb-12 w-full max-w-xl space-y-4 rounded-[10px] border border-[var(--border-hover)] bg-[var(--bg-emblem)] p-5 shadow-2xl">
        <div className="flex items-center justify-between gap-2 border-b border-[var(--border)] pb-3">
          <div>
            <h2 className="text-ui-14 font-semibold text-[var(--ink-primary)]">
              Task Scoping Session
            </h2>
            <p className="text-ui-11 text-[var(--ink-muted)]">
              Purpose: scope &amp; register a task with project context — does
              not start coding unless you ask.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <div
              role="group"
              aria-label="Task creation mode"
              className="inline-flex rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-0.5"
            >
              <button
                type="button"
                onClick={() => setEntryMode("agent")}
                className={`rounded-[3px] px-2 py-0.5 text-ui-11 font-medium ${
                  entryMode === "agent"
                    ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                    : "text-[var(--ink-muted)]"
                }`}
              >
                Ask Agent
              </button>
              <button
                type="button"
                onClick={() => setEntryMode("manual")}
                className={`rounded-[3px] px-2 py-0.5 text-ui-11 font-medium ${
                  entryMode === "manual"
                    ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                    : "text-[var(--ink-muted)]"
                }`}
              >
                Manual
              </button>
            </div>
            <button
              type="button"
              onClick={onClose}
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-11 text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
            >
              Esc
            </button>
          </div>
        </div>

        <div className="grid gap-2 sm:grid-cols-2">
          <select
            aria-label="Task project"
            value={projectId}
            disabled={Boolean(scopedResult)}
            onChange={(e) => setProjectId(e.target.value)}
            className="rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-12 text-[var(--ink-secondary)] disabled:opacity-60"
          >
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>

          {entryMode === "agent" && (
            <select
              aria-label="Scoping provider"
              value={providerOverride}
              onChange={(e) => setProviderOverride(e.target.value)}
              className="kleiber-mono rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-11h text-[var(--ink-secondary)]"
            >
              <option value="">Auto: fastest available provider</option>
              {providers
                .filter((p) => p.enabled)
                .map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.display_name}
                  </option>
                ))}
            </select>
          )}
        </div>

        {entryMode === "agent" ? (
          <div className="space-y-3">
            {scopedResult && (
              <div className="space-y-2.5 rounded-[8px] border border-[var(--border)] border-l-2 border-l-[var(--green)] bg-[var(--bg-window)] p-3.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-ui-11 font-semibold text-[var(--green)]">
                    {scopedResult.created
                      ? "Task created on board"
                      : "Task refined on board"}{" "}
                    ·{" "}
                    {KANBAN_COLUMNS.find(
                      (c) => c.status === scopedResult.task.status,
                    )?.title ?? scopedResult.task.status}
                  </span>
                  <span className="kleiber-mono text-ui-10 text-[var(--ink-muted)]">
                    {scopedResult.provider_name.split(" (")[0]} ·{" "}
                    {scopedResult.model}
                  </span>
                </div>
                <p className="text-ui-13 font-semibold text-[var(--ink-primary)]">
                  {scopedResult.task.title}
                </p>
                {(scopedResult.task.attachments?.length ?? 0) > 0 && (
                  <p className="text-ui-11 text-[var(--ink-muted)]">
                    {scopedResult.task.attachments?.length} image
                    {scopedResult.task.attachments?.length === 1 ? "" : "s"}{" "}
                    attached to the task
                  </p>
                )}
                {scopedResult.attachment_error && (
                  <p role="alert" className="text-ui-11 text-[var(--red)]">
                    The task was saved, but its images were not attached:{" "}
                    {scopedResult.attachment_error}
                  </p>
                )}
                <p className="text-ui-12 leading-relaxed text-[var(--ink-secondary)]">
                  {scopedResult.assistant_reply}
                </p>
                {scopedResult.follow_up_questions.length > 0 && (
                  <ul className="space-y-1 border-t border-[var(--border-subtle)] pt-2 text-ui-11h text-[var(--ink-body)]">
                    {scopedResult.follow_up_questions.map((q, idx) => (
                      <li key={idx}>• {q}</li>
                    ))}
                  </ul>
                )}
              </div>
            )}

            <form onSubmit={handleAgentSubmit} className="space-y-2.5">
              <ImageDropZone
                drafts={agentImages}
                onChange={setAgentImages}
                onSubscribeFileDrop={onSubscribeFileDrop}
                onPreviewImages={onPreviewImages}
                onPickImages={onPickImages}
              />

              <textarea
                rows={scopedResult ? 2 : 4}
                aria-label="Semantic task prompt"
                placeholder={
                  scopedResult
                    ? "Add more details, answer questions, or adjust scope..."
                    : "Describe what you want in natural language (e.g. 'Prepare a signed macOS .dmg release and GitHub download workflow')..."
                }
                value={prompt}
                onChange={(e) => setPrompt(e.target.value)}
                className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2 text-ui-13 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:border-[var(--border-hover)] focus:outline-none"
              />

              <div className="flex flex-wrap items-center justify-between gap-2">
                {scopedResult ? (
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={onClose}
                      className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 text-[var(--ink-primary)]"
                    >
                      Close Session
                    </button>
                    {scopedResult.task.status !== "in_progress" && (
                      <button
                        type="button"
                        onClick={async () => {
                          onClose();
                          await onStartScopedTask(scopedResult.task.id);
                        }}
                        className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-3 text-ui-12 text-[var(--blue)] hover:border-[var(--border-hover)]"
                      >
                        Start Implementing Now
                      </button>
                    )}
                  </div>
                ) : (
                  <button
                    type="button"
                    onClick={onClose}
                    className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 text-[var(--ink-secondary)]"
                  >
                    Cancel
                  </button>
                )}

                <button
                  type="submit"
                  disabled={scoping || !prompt.trim()}
                  className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-40"
                >
                  {scoping
                    ? "Scoping with agent..."
                    : scopedResult
                      ? "Refine Task"
                      : "Scope with Agent"}
                </button>
              </div>
            </form>
          </div>
        ) : (
          <form onSubmit={handleManualSubmit} className="space-y-3">
            <input
              type="text"
              placeholder="Task title..."
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2 text-ui-13 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:border-[var(--border-hover)] focus:outline-none"
            />

            <textarea
              rows={3}
              placeholder="Optional specification or acceptance criteria..."
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2 text-ui-12 text-[var(--ink-secondary)] placeholder-[var(--ink-ghost)] focus:border-[var(--border-hover)] focus:outline-none"
            />

            <ImageDropZone
              drafts={images}
              onChange={setImages}
              onSubscribeFileDrop={onSubscribeFileDrop}
              onPreviewImages={onPreviewImages}
              onPickImages={onPickImages}
            />

            <div className="grid grid-cols-2 gap-2">
              <select
                aria-label="Task priority"
                value={priority}
                onChange={(e) => setPriority(e.target.value as TaskPriority)}
                className="rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-12 text-[var(--ink-secondary)]"
              >
                <option value="high">High priority</option>
                <option value="medium">Medium priority</option>
                <option value="low">Low priority</option>
              </select>
              <select
                aria-label="Task complexity"
                value={complexity}
                onChange={(e) =>
                  setComplexity(e.target.value as TaskComplexity)
                }
                className="rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-12 text-[var(--ink-secondary)]"
              >
                <option value="light">Light tier</option>
                <option value="standard">Standard tier</option>
                <option value="deep">Deep tier</option>
              </select>
            </div>

            {createError && (
              <p role="alert" className="text-ui-11 text-[var(--red)]">
                {createError}
              </p>
            )}

            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={onClose}
                className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 text-[var(--ink-secondary)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
              >
                Create task
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}

interface WorkspaceDrawerProps {
  project: Project;
  memory: MemoryDocument | null;
  onChangePhase: (projectId: string, phase: ProjectPhase) => Promise<void>;
  onBootstrapMemory: (projectId: string) => Promise<void>;
  onSaveMemory: (projectId: string, content: string) => Promise<void>;
  onExportKanban: (projectId: string) => Promise<void>;
  onSyncSkills: (projectId: string) => Promise<void>;
  onMigrateHandoffs: (projectId: string) => Promise<void>;
  onImportTasks: (
    projectId: string,
    filePath: string,
    format: ImportFormat,
  ) => Promise<void>;
  onClose: () => void;
}

export function WorkspaceDrawer({
  project,
  memory,
  onChangePhase,
  onBootstrapMemory,
  onSaveMemory,
  onExportKanban,
  onSyncSkills,
  onMigrateHandoffs,
  onImportTasks,
  onClose,
}: WorkspaceDrawerProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const [importPath, setImportPath] = useState("");
  const [importFormat, setImportFormat] =
    useState<ImportFormat>("features_json");

  const editorValue = draft ?? memory?.content ?? "";

  async function handleSave() {
    await onSaveMemory(project.id, editorValue);
    setDraft(null);
  }

  async function handleImport(event: FormEvent) {
    event.preventDefault();
    if (!importPath.trim()) return;
    await onImportTasks(project.id, importPath.trim(), importFormat);
    setImportPath("");
  }

  return (
    <div
      role="dialog"
      aria-label="Workspace Memory & Settings"
      className="fixed inset-0 z-50 flex justify-end bg-black/55"
    >
      <div className="flex h-full w-full max-w-xl flex-col overflow-y-auto border-l border-[var(--border)] bg-[var(--bg-sidebar)] p-5 shadow-2xl">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3.5">
          <div>
            <h2 className="text-ui-14 font-semibold text-[var(--ink-primary)]">
              {project.name}
            </h2>
            <p className="kleiber-mono mt-0.5 text-ui-11 text-[var(--ink-muted)]">
              {projectKindLabel(project.kind)} · {project.relative_path}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-ui-11 text-[var(--ink-secondary)] hover:border-[var(--border-hover)]"
          >
            Close
          </button>
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-2">
          <label className="flex items-center gap-2 text-ui-12 text-[var(--ink-body)]">
            Focus Phase
            <select
              aria-label={`Phase of ${project.name}`}
              value={project.phase}
              onChange={(e) =>
                onChangePhase(project.id, e.target.value as ProjectPhase)
              }
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1 text-ui-12 text-[var(--ink-primary)]"
            >
              {PROJECT_PHASES.map((p) => (
                <option key={p} value={p}>
                  {phaseLabel(p)}
                </option>
              ))}
            </select>
          </label>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => onSyncSkills(project.id)}
              className="h-[28px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-2.5 text-ui-11h text-[var(--ink-secondary)] hover:border-[var(--border-hover)]"
            >
              Sync SKILL.md
            </button>
            <button
              type="button"
              onClick={() => onExportKanban(project.id)}
              className="h-[28px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-2.5 text-ui-11h text-[var(--ink-secondary)] hover:border-[var(--border-hover)]"
            >
              Export kanban.md
            </button>
            <button
              type="button"
              onClick={() => onMigrateHandoffs(project.id)}
              className="h-[28px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-2.5 text-ui-11h text-[var(--ink-secondary)] hover:border-[var(--border-hover)]"
            >
              Migrate handoffs
            </button>
          </div>
        </div>

        <div className="mt-5 flex flex-1 flex-col gap-2">
          <div className="flex items-center justify-between">
            <span className="text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              Shared Markdown Memory (MEMORY.md · L0)
            </span>
            {memory && (
              <span
                className={`kleiber-mono text-ui-10h ${
                  memory.exceeds_l0_limit
                    ? "text-[var(--amber)]"
                    : "text-[var(--green)]"
                }`}
              >
                {memory.total_lines} / 80 lines
              </span>
            )}
          </div>

          <textarea
            aria-label="MEMORY.md editor"
            rows={14}
            value={editorValue}
            onChange={(e) => setDraft(e.target.value)}
            className="kleiber-mono w-full flex-1 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3 text-ui-11h leading-relaxed text-[var(--ink-primary)] focus:border-[var(--border-hover)] focus:outline-none"
          />

          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={async () => {
                await onBootstrapMemory(project.id);
                setDraft(null);
              }}
              className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 text-[var(--ink-secondary)] hover:border-[var(--border-hover)]"
            >
              Auto-fill from repo
            </button>
            <button
              type="button"
              onClick={handleSave}
              className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
            >
              Save MEMORY.md
            </button>
          </div>
        </div>

        <form
          onSubmit={handleImport}
          className="mt-5 space-y-2 border-t border-[var(--border-subtle)] pt-4"
        >
          <span className="text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
            One-Shot Import into {project.name}
          </span>
          <div className="flex flex-wrap gap-2">
            <select
              aria-label="Import format"
              value={importFormat}
              onChange={(e) =>
                setImportFormat(e.target.value as ImportFormat)
              }
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-11h text-[var(--ink-secondary)]"
            >
              <option value="features_json">FEATURES.json</option>
              <option value="markdown_kanban">Markdown Kanban</option>
            </select>
            <input
              type="text"
              placeholder="~/Projects/demo/FEATURES.json"
              value={importPath}
              onChange={(e) => setImportPath(e.target.value)}
              className="kleiber-mono flex-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-11h text-[var(--ink-primary)] placeholder-[var(--ink-ghost)]"
            />
            <button
              type="submit"
              className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 text-[var(--ink-primary)] hover:border-[var(--border-hover)]"
            >
              Import
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
