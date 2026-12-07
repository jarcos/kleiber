import { useState, type FormEvent } from "react";
import type { TaskComplexity } from "../domain/health";
import {
  phaseLabel,
  PROJECT_PHASES,
  projectKindLabel,
  type ImportFormat,
  type MemoryDocument,
  type NewTaskInput,
  type Project,
  type ProjectKind,
  type ProjectPhase,
  type RegisterProjectCommand,
  type TaskPriority,
} from "../domain/portfolio";

interface RegisterProjectModalProps {
  onRegister: (command: RegisterProjectCommand) => Promise<void>;
  onClose: () => void;
}

export function RegisterProjectModal({
  onRegister,
  onClose,
}: RegisterProjectModalProps) {
  const [name, setName] = useState("");
  const [path, setPath] = useState("");
  const [kind, setKind] = useState<ProjectKind>("git_repository");
  const [phase, setPhase] = useState<ProjectPhase>("queue");

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (!name.trim() || !path.trim()) return;
    const slug = name
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-");
    await onRegister({
      id: `${slug}-${Date.now()}`,
      name: name.trim(),
      relative_path: path.trim(),
      kind,
      phase,
    });
    onClose();
  }

  return (
    <div
      role="dialog"
      aria-label="Register Workspace"
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/70 px-4 pt-28"
    >
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-md space-y-3 rounded-[10px] border border-[#3a3a3a] bg-[#1c1c1c] p-5 shadow-2xl"
      >
        <div className="flex items-center justify-between">
          <h2 className="text-[13.5px] font-semibold text-[#f5f5f5]">
            Register Workspace
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[5px] border border-[#2a2a2a] bg-[#272727] px-2 py-0.5 text-[11px] text-[#929292] hover:text-[#f5f5f5]"
          >
            Esc
          </button>
        </div>

        <input
          type="text"
          placeholder="Workspace name"
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="w-full rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-3 py-2 text-[13px] text-[#f5f5f5] placeholder-[#62626b] focus:border-[#3a3a3a] focus:outline-none"
        />
        <input
          type="text"
          placeholder="~/Projects/my-app"
          value={path}
          onChange={(e) => setPath(e.target.value)}
          className="kleiber-mono w-full rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-3 py-2 text-[12px] text-[#f5f5f5] placeholder-[#62626b] focus:border-[#3a3a3a] focus:outline-none"
        />

        <div className="grid grid-cols-2 gap-2">
          <select
            aria-label="Workspace kind"
            value={kind}
            onChange={(e) => setKind(e.target.value as ProjectKind)}
            className="rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-2 text-[12px] text-[#e5e5e5]"
          >
            <option value="git_repository">Git Repository</option>
            <option value="non_code_workspace">Non-Code Workspace</option>
          </select>
          <select
            aria-label="Initial phase"
            value={phase}
            onChange={(e) => setPhase(e.target.value as ProjectPhase)}
            className="rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-2 text-[12px] text-[#e5e5e5]"
          >
            {PROJECT_PHASES.map((p) => (
              <option key={p} value={p}>
                {phaseLabel(p)}
              </option>
            ))}
          </select>
        </div>

        <div className="flex justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onClose}
            className="h-[30px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] text-[#e5e5e5]"
          >
            Cancel
          </button>
          <button
            type="submit"
            className="h-[30px] rounded-[5px] bg-[#f5f5f5] px-3 text-[12px] font-medium text-[#111111] hover:bg-[#e5e5e5]"
          >
            Add workspace
          </button>
        </div>
      </form>
    </div>
  );
}

interface NewTaskModalProps {
  projects: Project[];
  defaultProjectId: string;
  onCreate: (input: NewTaskInput) => Promise<void>;
  onClose: () => void;
}

export function NewTaskModal({
  projects,
  defaultProjectId,
  onCreate,
  onClose,
}: NewTaskModalProps) {
  const [projectId, setProjectId] = useState(
    defaultProjectId || projects[0]?.id || "",
  );
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [priority, setPriority] = useState<TaskPriority>("medium");
  const [complexity, setComplexity] = useState<TaskComplexity>("standard");

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (!title.trim() || !projectId) return;
    await onCreate({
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
    });
    onClose();
  }

  return (
    <div
      role="dialog"
      aria-label="New Fresh-Context Task"
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/70 px-4 pt-28"
    >
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-md space-y-3 rounded-[10px] border border-[#3a3a3a] bg-[#1c1c1c] p-5 shadow-2xl"
      >
        <div className="flex items-center justify-between">
          <h2 className="text-[13.5px] font-semibold text-[#f5f5f5]">
            New Fresh-Context Task
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[5px] border border-[#2a2a2a] bg-[#272727] px-2 py-0.5 text-[11px] text-[#929292] hover:text-[#f5f5f5]"
          >
            Esc
          </button>
        </div>

        <select
          aria-label="Task project"
          value={projectId}
          onChange={(e) => setProjectId(e.target.value)}
          className="w-full rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-2 text-[12px] text-[#e5e5e5]"
        >
          {projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>

        <input
          type="text"
          placeholder="Task title..."
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          className="w-full rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-3 py-2 text-[13px] text-[#f5f5f5] placeholder-[#62626b] focus:border-[#3a3a3a] focus:outline-none"
        />

        <textarea
          rows={3}
          placeholder="Optional specification or acceptance criteria..."
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          className="w-full rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-3 py-2 text-[12px] text-[#e5e5e5] placeholder-[#62626b] focus:border-[#3a3a3a] focus:outline-none"
        />

        <div className="grid grid-cols-2 gap-2">
          <select
            aria-label="Task priority"
            value={priority}
            onChange={(e) => setPriority(e.target.value as TaskPriority)}
            className="rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-2 text-[12px] text-[#e5e5e5]"
          >
            <option value="high">High priority</option>
            <option value="medium">Medium priority</option>
            <option value="low">Low priority</option>
          </select>
          <select
            aria-label="Task complexity"
            value={complexity}
            onChange={(e) => setComplexity(e.target.value as TaskComplexity)}
            className="rounded-[6px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-2 text-[12px] text-[#e5e5e5]"
          >
            <option value="light">Light tier</option>
            <option value="standard">Standard tier</option>
            <option value="deep">Deep tier</option>
          </select>
        </div>

        <div className="flex justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onClose}
            className="h-[30px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] text-[#e5e5e5]"
          >
            Cancel
          </button>
          <button
            type="submit"
            className="h-[30px] rounded-[5px] bg-[#f5f5f5] px-3 text-[12px] font-medium text-[#111111] hover:bg-[#e5e5e5]"
          >
            Create task
          </button>
        </div>
      </form>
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
      className="fixed inset-0 z-50 flex justify-end bg-black/65"
    >
      <div className="flex h-full w-full max-w-xl flex-col border-l border-[#2a2a2a] bg-[#161616] p-5 shadow-2xl overflow-y-auto">
        <div className="flex items-center justify-between border-b border-[#242424] pb-3.5">
          <div>
            <h2 className="text-[14px] font-semibold text-[#f5f5f5]">
              {project.name}
            </h2>
            <p className="kleiber-mono mt-0.5 text-[11px] text-[#707070]">
              {projectKindLabel(project.kind)} · {project.relative_path}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[5px] border border-[#2a2a2a] bg-[#272727] px-2.5 py-1 text-[11px] text-[#e5e5e5] hover:border-[#3a3a3a]"
          >
            Close
          </button>
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-2">
          <label className="flex items-center gap-2 text-[12px] text-[#929292]">
            Focus Phase
            <select
              aria-label={`Phase of ${project.name}`}
              value={project.phase}
              onChange={(e) =>
                onChangePhase(project.id, e.target.value as ProjectPhase)
              }
              className="rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1 text-[12px] text-[#f5f5f5]"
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
              className="h-[28px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-2.5 text-[11.5px] text-[#e5e5e5] hover:border-[#3a3a3a]"
            >
              Sync SKILL.md
            </button>
            <button
              type="button"
              onClick={() => onExportKanban(project.id)}
              className="h-[28px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-2.5 text-[11.5px] text-[#e5e5e5] hover:border-[#3a3a3a]"
            >
              Export kanban.md
            </button>
          </div>
        </div>

        <div className="mt-5 flex flex-1 flex-col gap-2">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-medium uppercase tracking-[0.4px] text-[#707070]">
              Shared Markdown Memory (MEMORY.md · L0)
            </span>
            {memory && (
              <span
                className={`kleiber-mono text-[10.5px] ${
                  memory.exceeds_l0_limit
                    ? "text-[#d29922]"
                    : "text-[#3fb950]"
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
            className="kleiber-mono w-full flex-1 rounded-[8px] border border-[#2a2a2a] bg-[#111111] p-3 text-[11.5px] leading-relaxed text-[#e5e5e5] focus:border-[#3a3a3a] focus:outline-none"
          />

          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={async () => {
                await onBootstrapMemory(project.id);
                setDraft(null);
              }}
              className="h-[30px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] text-[#e5e5e5] hover:border-[#3a3a3a]"
            >
              Auto-fill from repo
            </button>
            <button
              type="button"
              onClick={handleSave}
              className="h-[30px] rounded-[5px] bg-[#f5f5f5] px-3.5 text-[12px] font-medium text-[#111111] hover:bg-[#e5e5e5]"
            >
              Save MEMORY.md
            </button>
          </div>
        </div>

        <form
          onSubmit={handleImport}
          className="mt-5 space-y-2 border-t border-[#242424] pt-4"
        >
          <span className="text-[11px] font-medium uppercase tracking-[0.4px] text-[#707070]">
            One-Shot Import into {project.name}
          </span>
          <div className="flex flex-wrap gap-2">
            <select
              aria-label="Import format"
              value={importFormat}
              onChange={(e) =>
                setImportFormat(e.target.value as ImportFormat)
              }
              className="rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1.5 text-[11.5px] text-[#e5e5e5]"
            >
              <option value="features_json">FEATURES.json</option>
              <option value="markdown_kanban">Markdown Kanban</option>
            </select>
            <input
              type="text"
              placeholder="~/Projects/demo/FEATURES.json"
              value={importPath}
              onChange={(e) => setImportPath(e.target.value)}
              className="kleiber-mono flex-1 rounded-[5px] border border-[#2a2a2a] bg-[#151515] px-2.5 py-1.5 text-[11.5px] text-[#e5e5e5] placeholder-[#62626b]"
            />
            <button
              type="submit"
              className="h-[30px] rounded-[5px] border border-[#2a2a2a] bg-[#222222] px-3 text-[12px] text-[#f5f5f5] hover:border-[#3a3a3a]"
            >
              Import
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
