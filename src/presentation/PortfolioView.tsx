import { useState, type FormEvent } from "react";
import {
  phaseLabel,
  PROJECT_PHASES,
  projectKindLabel,
  type MemoryDocument,
  type Project,
  type ProjectKind,
  type ProjectPhase,
  type RegisterProjectCommand,
} from "../domain/portfolio";

interface PortfolioViewProps {
  projects: Project[];
  selectedProjectId: string | null;
  memory: MemoryDocument | null;
  onRegisterProject: (command: RegisterProjectCommand) => Promise<void>;
  onChangePhase: (projectId: string, phase: ProjectPhase) => Promise<void>;
  onSelectProject: (projectId: string) => Promise<void>;
  onSaveMemory: (projectId: string, content: string) => Promise<void>;
  onExportKanban: (projectId: string) => Promise<void>;
  onSyncSkills: (projectId: string) => Promise<void>;
}

export function PortfolioView({
  projects,
  selectedProjectId,
  memory,
  onRegisterProject,
  onChangePhase,
  onSelectProject,
  onSaveMemory,
  onExportKanban,
  onSyncSkills,
}: PortfolioViewProps) {
  const [name, setName] = useState("");
  const [path, setPath] = useState("");
  const [kind, setKind] = useState<ProjectKind>("git_repository");
  const [phase, setPhase] = useState<ProjectPhase>("queue");
  const [memoryDraft, setMemoryDraft] = useState<string | null>(null);

  const editorValue = memoryDraft ?? memory?.content ?? "";

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (!name.trim() || !path.trim()) return;
    const slug = name
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-");
    await onRegisterProject({
      id: `${slug}-${Date.now()}`,
      name: name.trim(),
      relative_path: path.trim(),
      kind,
      phase,
    });
    setName("");
    setPath("");
  }

  async function handleSelect(id: string) {
    setMemoryDraft(null);
    await onSelectProject(id);
  }

  async function handleSave() {
    if (!selectedProjectId) return;
    await onSaveMemory(selectedProjectId, editorValue);
    setMemoryDraft(null);
  }

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <div className="space-y-4">
        <form
          onSubmit={handleSubmit}
          className="space-y-3 rounded-2xl border border-stone-800 bg-stone-900/70 p-4"
        >
          <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
            Register Project (Git or Non-Code Workspace)
          </h2>
          <div className="grid gap-2 sm:grid-cols-2">
            <input
              type="text"
              placeholder="Project name"
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
            />
            <input
              type="text"
              placeholder="~/Projects/my-app"
              value={path}
              onChange={(e) => setPath(e.target.value)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-sm text-stone-100"
            />
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              aria-label="Project kind"
              value={kind}
              onChange={(e) => setKind(e.target.value as ProjectKind)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
            >
              <option value="git_repository">Git Repository</option>
              <option value="non_code_workspace">Non-Code Workspace</option>
            </select>
            <select
              aria-label="Initial phase"
              value={phase}
              onChange={(e) => setPhase(e.target.value as ProjectPhase)}
              className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
            >
              {PROJECT_PHASES.map((p) => (
                <option key={p} value={p}>
                  {phaseLabel(p)}
                </option>
              ))}
            </select>
            <button
              type="submit"
              className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400"
            >
              Add project
            </button>
          </div>
        </form>

        <section className="space-y-2">
          {projects.map((project) => {
            const selected = project.id === selectedProjectId;
            return (
              <article
                key={project.id}
                className={`flex flex-wrap items-center justify-between gap-3 rounded-2xl border p-4 transition ${
                  selected
                    ? "border-amber-500/60 bg-stone-900"
                    : "border-stone-800 bg-stone-900/50"
                }`}
              >
                <button
                  type="button"
                  onClick={() => handleSelect(project.id)}
                  className="text-left"
                >
                  <p className="text-sm font-medium text-stone-100">
                    {project.name}
                  </p>
                  <p className="text-xs text-stone-500">
                    {projectKindLabel(project.kind)} · {project.relative_path}
                  </p>
                </button>

                <select
                  aria-label={`Phase of ${project.name}`}
                  value={project.phase}
                  onChange={(e) =>
                    onChangePhase(project.id, e.target.value as ProjectPhase)
                  }
                  className="rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1 text-xs text-stone-200"
                >
                  {PROJECT_PHASES.map((p) => (
                    <option key={p} value={p}>
                      {phaseLabel(p)}
                    </option>
                  ))}
                </select>
              </article>
            );
          })}
        </section>
      </div>

      <section className="rounded-2xl border border-stone-800 bg-stone-900/70 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wider text-stone-400">
              Shared Markdown Memory (MEMORY.md · L0)
            </h2>
            {memory && (
              <p className="mt-0.5 text-xs text-stone-500">
                {memory.total_lines} lines
                {memory.exceeds_l0_limit
                  ? " · exceeds L0 target (<= 80)"
                  : " · optimal size"}
              </p>
            )}
          </div>
          {selectedProjectId && (
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => onSyncSkills(selectedProjectId)}
                className="rounded-lg bg-stone-800 px-3 py-1.5 text-xs text-amber-200 hover:bg-stone-700"
              >
                Sync SKILL.md
              </button>
              <button
                type="button"
                onClick={() => onExportKanban(selectedProjectId)}
                className="rounded-lg bg-stone-800 px-3 py-1.5 text-xs text-stone-200 hover:bg-stone-700"
              >
                Export kanban.md
              </button>
              <button
                type="button"
                onClick={handleSave}
                className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400"
              >
                Save MEMORY.md
              </button>
            </div>
          )}
        </div>

        {selectedProjectId ? (
          <textarea
            aria-label="MEMORY.md editor"
            rows={16}
            value={editorValue}
            onChange={(e) => setMemoryDraft(e.target.value)}
            className="mt-3 w-full rounded-xl border border-stone-800 bg-stone-950 p-3 font-mono text-xs text-stone-200"
          />
        ) : (
          <p className="mt-4 text-sm text-stone-400">
            Select a project from your portfolio to view or edit its shared{" "}
            <code>MEMORY.md</code> file used across all connected agents.
          </p>
        )}
      </section>
    </div>
  );
}
