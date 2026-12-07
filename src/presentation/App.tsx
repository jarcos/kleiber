import { useCallback, useEffect, useState } from "react";
import type { SystemPort } from "../application/systemPort";
import {
  buildPaletteItems,
  type PaletteItem,
} from "../domain/commandPalette";
import type {
  HealthSummary,
  ModelRecommendation,
  TaskComplexity,
} from "../domain/health";
import type {
  BatchRunReport,
  BatchRunRequest,
  TelemetryOverview,
} from "../domain/orchestrator";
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
import type {
  ExecutionMode,
  LaunchPlan,
  QuotaState,
  SessionLogEntry,
  SessionRecord,
  VerificationOutcome,
} from "../domain/session";
import { CockpitView } from "./CockpitView";
import { CommandPalette } from "./CommandPalette";
import { KanbanView } from "./KanbanView";
import { LaunchModal } from "./LaunchModal";
import { OrchestratorView } from "./OrchestratorView";
import { PortfolioView } from "./PortfolioView";
import { SessionsView } from "./SessionsView";

type ActiveTab =
  | "cockpit"
  | "kanban"
  | "sessions"
  | "orchestrator"
  | "portfolio";

interface AppProps {
  system: SystemPort;
}

export function App({ system }: AppProps) {
  const [tab, setTab] = useState<ActiveTab>("cockpit");
  const [health, setHealth] = useState<HealthSummary | null>(null);
  const [quotas, setQuotas] = useState<QuotaState[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [projectFilter, setProjectFilter] = useState("");
  const [prioritizedOnly, setPrioritizedOnly] = useState(false);
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(
    null,
  );
  const [memory, setMemory] = useState<MemoryDocument | null>(null);
  const [complexity, setComplexity] = useState<TaskComplexity>("standard");
  const [recommendation, setRecommendation] =
    useState<ModelRecommendation | null>(null);
  const [launchTaskId, setLaunchTaskId] = useState<string | null>(null);
  const [launchMode, setLaunchMode] = useState<ExecutionMode>("conductor");
  const [providerOverride, setProviderOverride] = useState("");
  const [capabilitiesText, setCapabilitiesText] = useState("");
  const [launchPlan, setLaunchPlan] = useState<LaunchPlan | null>(null);
  const [launching, setLaunching] = useState(false);
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(
    null,
  );
  const [sessionLogs, setSessionLogs] = useState<SessionLogEntry[]>([]);
  const [tmuxOutput, setTmuxOutput] = useState<string | null>(null);
  const [lastVerification, setLastVerification] =
    useState<VerificationOutcome | null>(null);
  const [telemetry, setTelemetry] = useState<TelemetryOverview | null>(null);
  const [lastBatch, setLastBatch] = useState<BatchRunReport | null>(null);
  const [runningBatch, setRunningBatch] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reloadPortfolio = useCallback(async () => {
    const [nextProjects, nextTasks, nextSessions, nextQuotas, nextTelemetry] =
      await Promise.all([
        system.listProjects(),
        system.listTasks({
          project_id: projectFilter || null,
          status: null,
          priority: null,
          prioritized_only: prioritizedOnly,
        }),
        system.listSessions(null),
        system.listQuotas(),
        system.getTelemetryOverview(),
      ]);
    setProjects(nextProjects);
    setTasks(nextTasks);
    setSessions(nextSessions);
    setQuotas(nextQuotas);
    setTelemetry(nextTelemetry);
  }, [prioritizedOnly, projectFilter, system]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((open) => !open);
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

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

  const parseCapabilities = useCallback(
    () =>
      capabilitiesText
        .split(",")
        .map((c) => c.trim())
        .filter((c) => c.length > 0),
    [capabilitiesText],
  );

  useEffect(() => {
    if (!launchTaskId) return;
    let active = true;
    system
      .prepareTaskLaunch({
        task_id: launchTaskId,
        mode: launchMode,
        required_capabilities: parseCapabilities(),
        provider_override: providerOverride || null,
      })
      .then((plan) => {
        if (active) setLaunchPlan(plan);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(
            err instanceof Error ? err.message : "Failed to prepare launch",
          );
        }
      });
    return () => {
      active = false;
    };
  }, [launchMode, launchTaskId, parseCapabilities, providerOverride, system]);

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

  async function syncSkills(projectId: string) {
    await runAction(async () => {
      const report = await system.syncProjectSkills(projectId);
      setNotice(
        `Synced ${report.skills_synced} portable skills (${report.files_written.length} SKILL.md files written).`,
      );
    });
  }

  async function runBatch(request: BatchRunRequest) {
    await runAction(async () => {
      setRunningBatch(true);
      try {
        const report = await system.runAutonomousBatch(request);
        setLastBatch(report);
        setNotice(
          `Autonomous batch complete: ${report.closed}/${report.attempted} closed green, ${report.blocked} escalated.`,
        );
        await reloadPortfolio();
      } finally {
        setRunningBatch(false);
      }
    });
  }

  async function analyzeProposals() {
    await runAction(async () => {
      const created = await system.evaluateProposals();
      setNotice(`Telemetry analyzed: ${created.length} new proposal(s).`);
      await reloadPortfolio();
    });
  }

  async function decideProposal(proposalId: string, approve: boolean) {
    await runAction(async () => {
      const updated = await system.decideProposal(proposalId, approve);
      setNotice(
        `Proposal "${updated.title}" ${approve ? "approved" : "dismissed"}.`,
      );
      await reloadPortfolio();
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

  async function openTaskLauncher(taskId: string) {
    setError(null);
    setLaunchMode("conductor");
    setProviderOverride("");
    setCapabilitiesText("");
    setLaunchTaskId(taskId);
  }

  async function confirmLaunch() {
    if (!launchTaskId) return;
    await runAction(async () => {
      setLaunching(true);
      try {
        const record = await system.launchTaskSession({
          task_id: launchTaskId,
          mode: launchMode,
          required_capabilities: parseCapabilities(),
          provider_override: providerOverride || null,
        });
        setLaunchTaskId(null);
        setLaunchPlan(null);
        setNotice(
          `Session launched on ${record.provider_name} (${record.model}).`,
        );
        await reloadPortfolio();
        setSelectedSessionId(record.id);
        setSessionLogs(await system.readSessionLogs(record.id, 100));
        setTmuxOutput(null);
        setTab("sessions");
      } finally {
        setLaunching(false);
      }
    });
  }

  async function selectSession(session: SessionRecord) {
    await runAction(async () => {
      setSelectedSessionId(session.id);
      setSessionLogs(await system.readSessionLogs(session.id, 100));
      setTmuxOutput(null);
    });
  }

  async function refreshTmux(tmuxSession: string) {
    await runAction(async () => {
      setTmuxOutput(await system.tmuxCapturePane(tmuxSession));
    });
  }

  async function sendTmuxInput(tmuxSession: string, input: string) {
    await runAction(async () => {
      await system.tmuxSendKeys(tmuxSession, input);
      setTmuxOutput(await system.tmuxCapturePane(tmuxSession));
    });
  }

  async function resetQuota(providerId: string) {
    await runAction(async () => {
      await system.setProviderQuota(providerId, 100);
      setHealth(await system.getHealth());
      setRecommendation(await system.recommendRouting(complexity));
      setNotice(`Quota reset to 100% for ${providerId}.`);
      await reloadPortfolio();
    });
  }

  async function verifySessionGate(sessionId: string) {
    await runAction(async () => {
      const outcome = await system.verifySessionGate(sessionId);
      setLastVerification(outcome);
      setNotice(
        outcome.task_closed
          ? "Gate passed: task closed and MEMORY.md updated."
          : "Gate failed: task stays open in Verification.",
      );
      await reloadPortfolio();
    });
  }

  async function failoverSession(sessionId: string) {
    await runAction(async () => {
      const res = await system.failoverSession(sessionId);
      setNotice(
        `Failover from ${res.previous_provider} to ${res.new_session.provider_name} (handoff: ${res.handoff_path}).`,
      );
      await reloadPortfolio();
      setSelectedSessionId(res.new_session.id);
      setSessionLogs(await system.readSessionLogs(res.new_session.id, 100));
      setTmuxOutput(null);
    });
  }

  async function handlePaletteSelect(item: PaletteItem) {
    setPaletteOpen(false);
    switch (item.kind) {
      case "navigate":
        setTab(item.targetId as ActiveTab);
        break;
      case "select_project":
        setTab("portfolio");
        await selectProjectMemory(item.targetId);
        break;
      case "start_task":
        await openTaskLauncher(item.targetId);
        break;
      case "inspect_session": {
        const found = sessions.find((s) => s.id === item.targetId);
        if (found) {
          setTab("sessions");
          await selectSession(found);
        }
        break;
      }
    }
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
        <div className="mb-4">
          <h1 className="text-xl font-semibold tracking-tight text-amber-50">
            {health?.app_name ?? "Kleiber"}
          </h1>
          <p className="mt-0.5 text-xs text-stone-500">
            {health ? `v${health.version} · Open Source MIT` : "Orchestrator"}
          </p>
        </div>

        <button
          type="button"
          onClick={() => setPaletteOpen(true)}
          className="mb-4 flex w-full items-center justify-between rounded-xl border border-stone-800 bg-stone-900/70 px-3 py-1.5 text-xs text-stone-400 hover:border-stone-700 hover:text-stone-200"
        >
          <span>Quick jump...</span>
          <kbd className="rounded bg-stone-800 px-1.5 py-0.5 text-[10px] text-amber-300">
            ⌘K
          </kbd>
        </button>

        <nav className="space-y-1">
          {(
            [
              ["cockpit", "Cockpit"],
              ["kanban", "Unified Kanban"],
              ["sessions", "Sessions"],
              ["orchestrator", "Orchestrator & Insights"],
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
              quotas={quotas}
              projects={projects}
              tasks={tasks}
              complexity={complexity}
              recommendation={recommendation}
              onChangeComplexity={setComplexity}
              onResetQuota={resetQuota}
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
              onStartTask={openTaskLauncher}
              onImportTasks={importTasks}
            />
          )}

          {tab === "sessions" && (
            <SessionsView
              sessions={sessions}
              selectedSessionId={selectedSessionId}
              logs={sessionLogs}
              tmuxOutput={tmuxOutput}
              lastVerification={lastVerification}
              onSelectSession={selectSession}
              onRefreshTmux={refreshTmux}
              onSendTmuxInput={sendTmuxInput}
              onVerifyGate={verifySessionGate}
              onFailoverSession={failoverSession}
            />
          )}

          {tab === "orchestrator" && (
            <OrchestratorView
              projects={projects}
              overview={telemetry}
              lastBatch={lastBatch}
              runningBatch={runningBatch}
              onRunBatch={runBatch}
              onAnalyzeProposals={analyzeProposals}
              onDecideProposal={decideProposal}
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
              onSyncSkills={syncSkills}
            />
          )}
        </div>
      </main>

      {launchTaskId && launchPlan && (
        <LaunchModal
          plan={launchPlan}
          providers={health?.configured_providers ?? []}
          mode={launchMode}
          providerOverride={providerOverride}
          capabilitiesText={capabilitiesText}
          launching={launching}
          onChangeMode={setLaunchMode}
          onChangeProviderOverride={setProviderOverride}
          onChangeCapabilities={setCapabilitiesText}
          onConfirmLaunch={confirmLaunch}
          onClose={() => {
            setLaunchTaskId(null);
            setLaunchPlan(null);
          }}
        />
      )}
      {paletteOpen && (
        <CommandPalette
          items={buildPaletteItems(projects, tasks, sessions)}
          onSelect={handlePaletteSelect}
          onClose={() => setPaletteOpen(false)}
        />
      )}
    </div>
  );
}
