import { useCallback, useEffect, useState } from "react";
import type { SystemPort } from "../application/systemPort";
import type {
  HealthSummary,
  ModelRecommendation,
  TaskComplexity,
} from "../domain/health";
import type {
  ImportFormat,
  KanbanStatus,
  MemoryDocument,
  NewTaskInput,
  Project,
  ProjectPhase,
  RegisterProjectCommand,
  Task,
} from "../domain/portfolio";
import { CockpitView } from "./CockpitView";
import { KanbanView } from "./KanbanView";
import { PortfolioView } from "./PortfolioView";

type ActiveTab = "cockpit" | "kanban" | "portfolio";

interface AppProps {
  system: SystemPort;
}

export function App({ system }: AppProps) {
  const [tab, setTab] = useState<ActiveTab>("cockpit");
  const [health, setHealth] = useState<HealthSummary | null>(null);
  const [projects, setProjects] = useState<Project[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [projectFilter, setProjectFilter] = useState("");
  const [prioritizedOnly, setPrioritizedOnly] = useState(false);
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(
    null,
  );
  const [memory, setMemory] = useState<MemoryDocument | null>(null);
  const [complexity, setComplexity] = useState<TaskComplexity>("standard");
  const [recommendation, setRecommendation] =
    useState<ModelRecommendation | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reloadPortfolio = useCallback(async () => {
    const [nextProjects, nextTasks] = await Promise.all([
      system.listProjects(),
      system.listTasks({
        project_id: projectFilter || null,
        status: null,
        priority: null,
        prioritized_only: prioritizedOnly,
      }),
    ]);
    setProjects(nextProjects);
    setTasks(nextTasks);
  }, [prioritizedOnly, projectFilter, system]);

  useEffect(() => {
    let active = true;
    system
      .getHealth()
      .then((res) => {
        if (active) setHealth(res);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(
            err instanceof Error
              ? err.message
              : "Failed to read Kleiber health",
          );
        }
      });
    return () => {
      active = false;
    };
  }, [system]);

  useEffect(() => {
    let active = true;
    reloadPortfolio().catch((err: unknown) => {
      if (active) {
        setError(
          err instanceof Error ? err.message : "Failed to load portfolio",
        );
      }
    });
    return () => {
      active = false;
    };
  }, [reloadPortfolio]);

  useEffect(() => {
    let active = true;
    system
      .recommendRouting(complexity)
      .then((rec) => {
        if (active) setRecommendation(rec);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(
            err instanceof Error ? err.message : "Failed to compute routing",
          );
        }
      });
    return () => {
      active = false;
    };
  }, [complexity, system]);

  async function runAction(action: () => Promise<void>) {
    try {
      setError(null);
      await action();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : "Operation failed");
    }
  }

  async function registerProject(command: RegisterProjectCommand) {
    await runAction(async () => {
      await system.registerProject(command);
      setNotice(`Project "${command.name}" registered.`);
      await reloadPortfolio();
    });
  }

  async function changePhase(projectId: string, phase: ProjectPhase) {
    await runAction(async () => {
      await system.changeProjectPhase(projectId, phase);
      await reloadPortfolio();
    });
  }

  async function selectProjectMemory(projectId: string) {
    await runAction(async () => {
      setSelectedProjectId(projectId);
      setMemory(await system.readMemory(projectId));
    });
  }

  async function saveMemory(projectId: string, content: string) {
    await runAction(async () => {
      setMemory(await system.saveMemory(projectId, content));
      setNotice("MEMORY.md saved to disk.");
    });
  }

  async function exportKanban(projectId: string) {
    await runAction(async () => {
      const path = await system.exportKanban(projectId);
      setNotice(`Kanban exported to ${path}`);
    });
  }

  async function createTask(input: NewTaskInput) {
    await runAction(async () => {
      await system.createTask(input);
      setNotice(`Task "${input.title}" created.`);
      await reloadPortfolio();
    });
  }

  async function moveTask(taskId: string, status: KanbanStatus) {
    await runAction(async () => {
      await system.moveTask(taskId, status);
      await reloadPortfolio();
    });
  }

  async function blockTask(taskId: string, reason: string) {
    await runAction(async () => {
      await system.blockTask(taskId, reason);
      await reloadPortfolio();
    });
  }

  async function unblockTask(taskId: string) {
    await runAction(async () => {
      await system.unblockTask(taskId);
      await reloadPortfolio();
    });
  }

  async function importTasks(
    projectId: string,
    filePath: string,
    format: ImportFormat,
  ) {
    await runAction(async () => {
      const res = await system.importTasks(projectId, filePath, format);
      setNotice(
        `Import completed: ${res.imported} imported, ${res.skipped_duplicates} duplicates skipped.`,
      );
      await reloadPortfolio();
    });
  }

  return (
    <div className="flex min-h-screen bg-stone-950 text-stone-100">
      <aside className="w-56 shrink-0 border-r border-stone-800 bg-stone-950/90 p-4">
        <div className="mb-6">
          <h1 className="text-xl font-semibold tracking-tight text-amber-50">
            {health?.app_name ?? "Kleiber"}
          </h1>
          <p className="mt-0.5 text-xs text-stone-500">
            {health ? `v${health.version} · Open Source MIT` : "Orchestrator"}
          </p>
        </div>

        <nav className="space-y-1">
          {(
            [
              ["cockpit", "Cockpit"],
              ["kanban", "Unified Kanban"],
              ["portfolio", "Portfolio & Memory"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className={`w-full rounded-xl px-3 py-2 text-left text-sm font-medium transition ${
                tab === id
                  ? "bg-amber-500/15 text-amber-200"
                  : "text-stone-400 hover:bg-stone-900 hover:text-stone-200"
              }`}
            >
              {label}
            </button>
          ))}
        </nav>
      </aside>

      <main className="flex-1 p-6">
        <div className="mx-auto max-w-6xl space-y-5">
          {error && (
            <div
              role="alert"
              className="rounded-xl border border-rose-500/40 bg-rose-950/50 p-3 text-sm text-rose-200"
            >
              {error}
            </div>
          )}
          {notice && (
            <div
              role="status"
              className="rounded-xl border border-emerald-500/30 bg-emerald-950/40 p-3 text-sm text-emerald-200"
            >
              {notice}
            </div>
          )}

          {tab === "cockpit" && (
            <CockpitView
              health={health}
              projects={projects}
              tasks={tasks}
              complexity={complexity}
              recommendation={recommendation}
              onChangeComplexity={setComplexity}
              onUnblockTask={unblockTask}
              onOpenKanban={() => setTab("kanban")}
            />
          )}

          {tab === "kanban" && (
            <KanbanView
              projects={projects}
              tasks={tasks}
              projectFilter={projectFilter}
              prioritizedOnly={prioritizedOnly}
              onChangeProjectFilter={setProjectFilter}
              onChangePrioritizedOnly={setPrioritizedOnly}
              onCreateTask={createTask}
              onMoveTask={moveTask}
              onBlockTask={blockTask}
              onUnblockTask={unblockTask}
              onImportTasks={importTasks}
            />
          )}

          {tab === "portfolio" && (
            <PortfolioView
              projects={projects}
              selectedProjectId={selectedProjectId}
              memory={memory}
              onRegisterProject={registerProject}
              onChangePhase={changePhase}
              onSelectProject={selectProjectMemory}
              onSaveMemory={saveMemory}
              onExportKanban={exportKanban}
            />
          )}
        </div>
      </main>
    </div>
  );
}
