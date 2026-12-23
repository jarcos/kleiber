import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { SystemPort } from "../application/systemPort";
import type { FileDropEvent } from "../domain/terminalDrop";
import {
  buildPaletteItems,
  type PaletteItem,
} from "../domain/commandPalette";
import {
  buildProjectLiveSessionTabs,
  buildSharedWorkspaceNotice,
  buildTaskRowPresentation,
  filterTasksForScope,
  partitionProjects,
  splitNowAndDone,
  type SidebarScope,
  type TaskListTab,
  isWideScope,
} from "../domain/conductorStage";
import {
  cycleIndex,
  matchShortcut,
  resolveNewTabIntent,
  type ShortcutAction,
} from "../domain/shortcuts";
import type { HealthSummary } from "../domain/health";
import type {
  OnboardingProgressEvent,
  OnboardingReport,
  OnboardingRequest,
} from "../domain/onboarding";
import type {
  BatchRunReport,
  BatchRunRequest,
  TelemetryOverview,
} from "../domain/orchestrator";
import type {
  ImportFormat,
  MemoryDocument,
  NewTaskInput,
  Project,
  ProjectPhase,
  Task,
} from "../domain/portfolio";
import {
  extractErrorMessage,
  resumeNotice,
  worktreeReleaseNotice,
  type WorktreeRelease,
  type ExecutionMode,
  type LaunchPlan,
  type QuotaState,
  type SessionLogEntry,
  type SessionRecord,
  type VerificationOutcome,
} from "../domain/session";
import {
  type AppSettings,
  type ProviderReadiness,
  type UpdateInfo,
} from "../domain/settings";
import type {
  TriageSessionRequest,
  TriageSessionResponse,
} from "../domain/triage";
import {
  PANEL_LIMITS,
  panelWidth,
  resetPanelWidth,
  shellGridColumns,
  toggleCollapsed,
} from "../domain/layout";
import { TerminalAppearanceContext } from "./appearanceContext";
import { CommandPalette } from "./CommandPalette";
import { ConductorStage } from "./ConductorStage";
import { KeyboardShortcutsModal } from "./KeyboardShortcutsModal";
import { NewWorkspaceModal } from "./NewWorkspaceModal";
import { OrchestratorView } from "./OrchestratorView";
import { SettingsModal } from "./SettingsModal";
import { ResizeHandle } from "./ResizeHandle";
import { Sidebar } from "./Sidebar";
import { Spinner, type BusyActionKey } from "./Spinner";
import { moveWithinGroup } from "../domain/taskOrder";
import { TaskListPane } from "./TaskListPane";
import { NewTaskModal, WorkspaceDrawer } from "./WorkspaceModals";
import { GodModeView } from "./GodModeView";
import { InboxView } from "./InboxView";
import { ProjectWorkspace, type InspectorTab } from "./ProjectWorkspace";
import {
  buildGodModeIndicator,
  type GodModeOverview,
} from "../domain/godMode";
import {
  buildUnifiedInbox,
  type LeadThread,
} from "../domain/lead";
import { useAppearance } from "./useAppearance";
import { useLayout } from "./useLayout";

interface AppProps {
  system: SystemPort;
}

export function App({ system }: AppProps) {
  const [health, setHealth] = useState<HealthSummary | null>(null);
  const [quotas, setQuotas] = useState<QuotaState[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [telemetry, setTelemetry] = useState<TelemetryOverview | null>(null);
  const [godMode, setGodMode] = useState<GodModeOverview | null>(null);

  const [scope, setScope] = useState<SidebarScope>({ kind: "ready" });
  const scopeInitializedRef = useRef(false);
  const [rhythm, setRhythm] = useState<ExecutionMode>("conductor");
  const [listTab, setListTab] = useState<TaskListTab>("now");
  const [activeTaskId, setActiveTaskId] = useState<string | null>(null);

  const [providerOverride, setProviderOverride] = useState("");
  const [capabilitiesText, setCapabilitiesText] = useState("");
  const [launchPlan, setLaunchPlan] = useState<LaunchPlan | null>(null);
  const [planError, setPlanError] = useState<string | null>(null);
  const [planAttempt, setPlanAttempt] = useState(0);
  /** Session picked explicitly in the palette; null follows the task's latest one. */
  const [pickedSessionId, setPickedSessionId] = useState<string | null>(null);
  const [launching, setLaunching] = useState(false);
  const [sessionLogs, setSessionLogs] = useState<SessionLogEntry[]>([]);
  const [lastVerification, setLastVerification] =
    useState<VerificationOutcome | null>(null);
  const [lastBatch, setLastBatch] = useState<BatchRunReport | null>(null);
  const [runningBatch, setRunningBatch] = useState(false);

  const [paletteOpen, setPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [sidebarHidden, setSidebarHidden] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [readiness, setReadiness] = useState<ProviderReadiness[]>([]);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [registerModalOpen, setRegisterModalOpen] = useState(false);
  const [newTaskModalOpen, setNewTaskModalOpen] = useState(false);
  const [drawerProjectId, setDrawerProjectId] = useState<string | null>(null);
  const [memory, setMemory] = useState<MemoryDocument | null>(null);
  const [leadThread, setLeadThread] = useState<LeadThread | null>(null);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("tasks");
  const [inspectorOpen, setInspectorOpen] = useState(true);
  /** Projects whose Lead is currently working on a reply. */
  const [sendingLeadFor, setSendingLeadFor] = useState<string[]>([]);
  const [failingOverLead, setFailingOverLead] = useState(false);

  const [notice, setNotice] = useState<string | null>(null);
  const [worktreeNotice, setWorktreeNotice] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busyState, setBusyState] = useState<{
    key: BusyActionKey;
    label: string;
  } | null>(null);
  const busyLockRef = useRef(false);
  const [waitingBySession, setWaitingBySession] = useState<
    Record<string, string>
  >({});
  const [exitedBySession, setExitedBySession] = useState<
    Record<string, boolean>
  >({});

  const reportAppearanceError = useCallback((err: unknown) => {
    setError(extractErrorMessage(err, "Failed to access appearance settings"));
  }, []);
  const {
    appearance,
    effectiveTheme,
    update: updateAppearance,
  } = useAppearance(system, reportAppearanceError);
  const reportLayoutError = useCallback((err: unknown) => {
    setError(extractErrorMessage(err, "Failed to access layout settings"));
  }, []);
  const { layout, preview, commit, change } = useLayout(
    system,
    reportLayoutError,
  );
  const listSystemFonts = useCallback(
    () => system.listSystemFonts(),
    [system],
  );

  const reloadAll = useCallback(async () => {
    const [nextProjects, nextTasks, nextSessions, nextQuotas, nextTelemetry] =
      await Promise.all([
        system.listProjects(),
        system.listTasks({
          project_id: null,
          status: null,
          priority: null,
          prioritized_only: false,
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

    if (!scopeInitializedRef.current && nextProjects.length > 0) {
      const firstFocused =
        nextProjects.find((p) => p.phase === "prioritized") ?? nextProjects[0];
      if (firstFocused) {
        setScope({ kind: "project", projectId: firstFocused.id });
      }
      scopeInitializedRef.current = true;
    }
  }, [system]);

  const reloadAllRef = useRef(reloadAll);
  reloadAllRef.current = reloadAll;

  const clearExitedIndicator = useCallback(
    (tmuxSession: string | null | undefined) => {
      if (!tmuxSession) return;
      setExitedBySession((prev) => {
        if (!(tmuxSession in prev)) return prev;
        const next = { ...prev };
        delete next[tmuxSession];
        return next;
      });
    },
    [],
  );

  const clearSessionIndicators = useCallback(
    (tmuxSession: string | null | undefined) => {
      if (!tmuxSession) return;
      setWaitingBySession((prev) => {
        if (!(tmuxSession in prev)) return prev;
        const next = { ...prev };
        delete next[tmuxSession];
        return next;
      });
      clearExitedIndicator(tmuxSession);
    },
    [clearExitedIndicator],
  );

  useEffect(() => {
    let active = true;
    Promise.all([system.getHealth(), system.getSettings()])
      .then(([res, loadedSettings]) => {
        if (active) {
          setHealth(res);
          setSettings(loadedSettings);
        }
      })
      .catch((err: unknown) => {
        if (active) {
          setError(extractErrorMessage(err, "Failed to read Kleiber health"));
        }
      });
    return () => {
      active = false;
    };
  }, [system]);

  useEffect(() => {
    let active = true;
    reloadAll().catch((err: unknown) => {
      if (active) {
        setError(extractErrorMessage(err, "Failed to load portfolio"));
      }
    });
    return () => {
      active = false;
    };
  }, [reloadAll]);

  useEffect(() => {
    let active = true;
    system
      .syncLiveQuotas()
      .then((synced) => {
        if (active) setQuotas(synced);
      })
      .catch(() => {
        // Non-blocking startup probe; persisted quotas remain visible.
      });
    system
      .checkProvidersReadiness()
      .then((statusList) => {
        if (active) setReadiness(statusList);
      })
      .catch(() => {
        // Non-blocking startup auth check.
      });
    system
      .checkUpdate()
      .then((info) => {
        if (active) setUpdateInfo(info);
      })
      .catch(() => {
        // Offline or dev builds skip silent update errors.
      });
    let stopNeedsInput: (() => void) | null = null;
    void system
      .onPtyNeedsInput((session, reason) => {
        if (!active) return;
        setWaitingBySession((prev) => ({ ...prev, [session]: reason }));
        setNotice(`Agent waiting for input: ${reason}`);
      })
      .then((unlisten) => {
        if (active) {
          stopNeedsInput = unlisten;
        } else {
          unlisten();
        }
      })
      .catch(() => {});
    let stopExit: (() => void) | null = null;
    void system
      .onPtyExit((session) => {
        if (!active) return;
        setExitedBySession((prev) => ({ ...prev, [session]: true }));
        setWaitingBySession((prev) => {
          if (!(session in prev)) return prev;
          const next = { ...prev };
          delete next[session];
          return next;
        });
        void reloadAllRef.current();
      })
      .then((unlisten) => {
        if (active) {
          stopExit = unlisten;
        } else {
          unlisten();
        }
      })
      .catch(() => {});
    return () => {
      active = false;
      stopNeedsInput?.();
      stopExit?.();
    };
  }, [system]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 4500);
    return () => window.clearTimeout(timer);
  }, [notice]);

  useEffect(() => {
    if (!error) return;
    const timer = window.setTimeout(() => setError(null), 8000);
    return () => window.clearTimeout(timer);
  }, [error]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setPaletteOpen(false);
        setShortcutsOpen(false);
        setSettingsOpen(false);
        setRegisterModalOpen(false);
        setNewTaskModalOpen(false);
        setDrawerProjectId(null);
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  // Capture phase: app shortcuts win over a focused terminal or text input.
  const shortcutRef = useRef<(action: ShortcutAction) => void>(() => {});
  useEffect(() => {
    function handleShortcut(event: KeyboardEvent) {
      const action = matchShortcut(event);
      if (!action) return;
      event.preventDefault();
      event.stopPropagation();
      // Holding a key down must not launch or close things repeatedly.
      if (!event.repeat) shortcutRef.current(action);
    }
    window.addEventListener("keydown", handleShortcut, true);
    return () => window.removeEventListener("keydown", handleShortcut, true);
  }, []);

  const { focused, parked } = useMemo(
    () => partitionProjects(projects, tasks, sessions),
    [projects, sessions, tasks],
  );

  const scopedTasks = useMemo(
    () => filterTasksForScope(tasks, scope),
    [scope, tasks],
  );
  const { now: nowTasks, done: doneTasks } = useMemo(
    () => splitNowAndDone(scopedTasks),
    [scopedTasks],
  );
  const openInputRequests = useMemo(
    () => godMode?.waiting ?? [],
    [godMode?.waiting],
  );
  const nowRows = useMemo(
    () =>
      nowTasks.map((t) =>
        buildTaskRowPresentation(t, projects, sessions, openInputRequests),
      ),
    [nowTasks, projects, sessions, openInputRequests],
  );
  const doneRows = useMemo(
    () =>
      doneTasks.map((t) =>
        buildTaskRowPresentation(t, projects, sessions, openInputRequests),
      ),
    [doneTasks, projects, sessions, openInputRequests],
  );

  // The project inspector lists Active and Done side by side, so either can be selected there.
  // Only the Ready Queue list is limited to its current tab.
  const visibleRows = listTab === "now" ? nowRows : doneRows;
  const selectableRows =
    scope.kind === "project" ? [...nowRows, ...doneRows] : visibleRows;
  const activeRow =
    selectableRows.find((r) => r.task.id === activeTaskId) ??
    (scope.kind === "project" ? nowRows : visibleRows)[0] ??
    null;
  const selectedTaskId = activeRow?.task.id ?? null;
  const earlierSession =
    sessions.find(
      (s) =>
        s.id === pickedSessionId &&
        s.task_id === selectedTaskId &&
        s.id !== activeRow?.latestSession?.id,
    ) ?? null;
  const stageRow =
    activeRow && earlierSession
      ? { ...activeRow, latestSession: earlierSession }
      : activeRow;
  const latestSessionId = stageRow?.latestSession?.id ?? null;

  const parseCapabilities = useCallback(
    () =>
      capabilitiesText
        .split(",")
        .map((c) => c.trim())
        .filter((c) => c.length > 0),
    [capabilitiesText],
  );

  useEffect(() => {
    const hasStage = scope.kind === "project" || scope.kind === "ready";
    if (!selectedTaskId || !hasStage) {
      setLaunchPlan(null);
      setPlanError(null);
      return;
    }
    let active = true;
    // Never show one task's plan or error while another task's is being prepared.
    setLaunchPlan((plan) => (plan?.task_id === selectedTaskId ? plan : null));
    setPlanError(null);
    system
      .prepareTaskLaunch({
        task_id: selectedTaskId,
        mode: rhythm,
        required_capabilities: parseCapabilities(),
        provider_override: providerOverride || null,
      })
      .then((plan) => {
        if (active) setLaunchPlan(plan);
      })
      .catch((err: unknown) => {
        if (!active) return;
        setLaunchPlan(null);
        setPlanError(extractErrorMessage(err, "Unknown error"));
      });
    return () => {
      active = false;
    };
  }, [
    parseCapabilities,
    planAttempt,
    providerOverride,
    rhythm,
    scope,
    selectedTaskId,
    system,
  ]);

  useEffect(() => {
    if (!latestSessionId) {
      setSessionLogs([]);
      return;
    }
    let active = true;
    system
      .readSessionLogs(latestSessionId, 100)
      .then((logs) => {
        if (active) setSessionLogs(logs);
      })
      .catch(() => {
        if (active) setSessionLogs([]);
      });
    return () => {
      active = false;
    };
  }, [latestSessionId, system]);

  async function runAction(action: () => Promise<void>) {
    try {
      setError(null);
      await action();
    } catch (err: unknown) {
      setError(extractErrorMessage(err));
    }
  }

  async function runBusyAction(
    key: BusyActionKey,
    label: string,
    action: () => Promise<void>,
  ) {
    if (busyLockRef.current) return;
    busyLockRef.current = true;
    setBusyState({ key, label });
    try {
      await runAction(action);
    } finally {
      busyLockRef.current = false;
      setBusyState(null);
    }
  }

  async function openWorkspaceDrawer(projectId: string) {
    await runAction(async () => {
      setDrawerProjectId(projectId);
      setMemory(await system.readMemory(projectId));
    });
  }

  async function onboardWorkspace(
    request: OnboardingRequest,
  ): Promise<OnboardingReport> {
    const report = await system.onboardWorkspace(request);
    setNotice(
      `Workspace "${report.project.name}" added (${report.analysis.stack.length > 0 ? report.analysis.stack.slice(0, 3).join(", ") : "ready"}).`,
    );
    setScope({ kind: "project", projectId: report.project.id });
    setListTab("now");
    await reloadAll();
    return report;
  }

  const pickWorkspaceDirectory = useCallback(
    () => system.pickWorkspaceDirectory(),
    [system],
  );

  const subscribeOnboardingProgress = useCallback(
    (handler: (event: OnboardingProgressEvent) => void) =>
      system.onOnboardingProgress(handler),
    [system],
  );

  async function changePhase(projectId: string, phase: ProjectPhase) {
    await runAction(async () => {
      await system.changeProjectPhase(projectId, phase);
      await reloadAll();
    });
  }

  const previewImages = useCallback(
    (paths: string[]) => system.previewImageSources(paths),
    [system],
  );
  const pickImages = useCallback(() => system.pickImageFiles(), [system]);
  const loadAttachmentPreview = useCallback(
    (taskId: string, storedPath: string) =>
      system.taskAttachmentPreview(taskId, storedPath),
    [system],
  );

  /** Optimistic reorder: the list moves at once; on failure the saved order comes back. */
  async function reorderTask(taskId: string, toIndex: number) {
    const next = moveWithinGroup(tasks, taskId, toIndex);
    if (!next) return;
    setTasks(next);
    try {
      await system.reorderTasks(taskId, toIndex);
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to reorder tasks"));
      try {
        await reloadAll();
      } catch (reloadErr) {
        setError(extractErrorMessage(reloadErr, "Failed to reload tasks"));
      }
    }
  }

  async function deleteTask(taskId: string) {
    await runAction(async () => {
      await system.deleteTask(taskId);
      setNotice("Task deleted.");
      await reloadAll();
    });
  }

  async function removeAttachment(taskId: string, storedPath: string) {
    await runAction(async () => {
      await system.removeTaskAttachment(taskId, storedPath);
      await reloadAll();
    });
  }

  /** Resolves to an error message when the task could not be created, so the form stays open. */
  async function createTask(
    input: NewTaskInput,
    attachmentPaths: string[],
  ): Promise<string | null> {
    try {
      setError(null);
      const created = await system.createTask(input, attachmentPaths);
      setNotice(`Task "${created.title}" created.`);
      setListTab("now");
      setActiveTaskId(created.id);
      setPickedSessionId(null);
      // The Ready Queue lists every project; anywhere else, show the project that got the task.
      if (
        scope.kind !== "ready" ||
        (created.status !== "todo" && created.status !== "in_progress")
      ) {
        setScope({ kind: "project", projectId: created.project_id });
        setInspectorTab("tasks");
        setInspectorOpen(true);
      }
      await reloadAll();
      return null;
    } catch (err: unknown) {
      return extractErrorMessage(err);
    }
  }

  async function triageTaskTurn(
    request: TriageSessionRequest,
  ): Promise<TriageSessionResponse | null> {
    let result: TriageSessionResponse | null = null;
    await runAction(async () => {
      result = await system.triageTaskTurn(request);
      setScope({ kind: "project", projectId: result.task.project_id });
      setListTab("now");
      setActiveTaskId(result.task.id);
      setNotice(
        result.created
          ? `Task "${result.task.title}" scoped and added to board.`
          : `Task "${result.task.title}" refined on board.`,
      );
      await reloadAll();
    });
    return result;
  }

  async function startSpecificTask(taskId: string) {
    await runBusyAction("launch", "Starting agent session...", async () => {
      setLaunching(true);
      try {
        const record = await system.launchTaskSession({
          task_id: taskId,
          mode: rhythm,
          required_capabilities: parseCapabilities(),
          provider_override: providerOverride || null,
        });
        clearExitedIndicator(record.tmux_session);
        setActiveTaskId(taskId);
        setNotice(
          `Session launched on ${record.provider_name} (${record.model}).`,
        );
        await reloadAll();
        setSessionLogs(await system.readSessionLogs(record.id, 100));
      } finally {
        setLaunching(false);
      }
    });
  }

  async function unblockTask(taskId: string) {
    await runBusyAction("unblock", "Unblocking task...", async () => {
      await system.unblockTask(taskId);
      setNotice("Decision applied — task is ready to launch.");
      await reloadAll();
    });
  }

  async function blockTask(taskId: string, reason: string) {
    await runBusyAction("block", "Pausing task...", async () => {
      await system.blockTask(taskId, reason);
      setNotice("Decision blocker recorded on task.");
      await reloadAll();
    });
  }

  function showWorktreeReleases(releases: WorktreeRelease[]) {
    if (releases.length > 0) {
      setWorktreeNotice((current) => [
        ...new Set([...current, ...releases.map(worktreeReleaseNotice)]),
      ]);
    }
  }

  async function markDone(taskId: string) {
    await runBusyAction("done", "Closing task and session...", async () => {
      const outcome = await system.moveTask(taskId, "done");
      showWorktreeReleases(outcome.worktree_releases);
      for (const s of sessions) {
        if (s.task_id === taskId) {
          clearSessionIndicators(s.tmux_session);
        }
      }
      setNotice("Task marked Done.");
      await reloadAll();
    });
  }

  async function launchSession(initialMessage?: string) {
    if (!selectedTaskId) return;
    setPickedSessionId(null);
    await runBusyAction("launch", "Starting agent session...", async () => {
      setLaunching(true);
      try {
        const record = await system.launchTaskSession({
          task_id: selectedTaskId,
          mode: rhythm,
          required_capabilities: parseCapabilities(),
          provider_override: providerOverride || null,
          initial_message: initialMessage?.trim() || null,
          resume: false,
        });
        clearExitedIndicator(record.tmux_session);
        setNotice(
          `Session launched on ${record.provider_name} (${record.model}).`,
        );
        await reloadAll();
        setSessionLogs(await system.readSessionLogs(record.id, 100));
      } finally {
        setLaunching(false);
      }
    });
  }

  async function resumeSession(initialMessage?: string) {
    if (!selectedTaskId) return;
    const previous = activeRow?.latestSession ?? null;
    await runBusyAction("resume", "Resuming previous session...", async () => {
      setLaunching(true);
      try {
        const record = await system.launchTaskSession({
          task_id: selectedTaskId,
          mode: rhythm,
          required_capabilities: parseCapabilities(),
          provider_override: providerOverride || null,
          initial_message: initialMessage?.trim() || null,
          resume: true,
        });
        clearExitedIndicator(record.tmux_session);
        setNotice(resumeNotice(record, previous, quotas));
        await reloadAll();
        setSessionLogs(await system.readSessionLogs(record.id, 100));
      } finally {
        setLaunching(false);
      }
    });
  }

  async function verifySessionGate(sessionId: string) {
    await runBusyAction("gate", "Running .gate verification...", async () => {
      const target = sessions.find((s) => s.id === sessionId);
      const outcome = await system.verifySessionGate(sessionId);
      showWorktreeReleases(outcome.worktree_releases);
      setLastVerification(outcome);
      if (outcome.task_closed) {
        clearSessionIndicators(target?.tmux_session);
      }
      setNotice(
        outcome.task_closed
          ? `${outcome.evaluation.verdict === "passed" ? "Gate passed: task closed" : "No gate configured: task closed without verification"}${outcome.memory_updated ? " and MEMORY.md updated" : ""}.`
          : "Gate failed: task stays open in Verification.",
      );
      await reloadAll();
    });
  }

  async function failoverSession(sessionId: string) {
    await runBusyAction(
      "failover",
      "Failing over to backup provider...",
      async () => {
        const target = sessions.find((s) => s.id === sessionId);
        const res = await system.failoverSession(sessionId);
        clearSessionIndicators(target?.tmux_session);
        clearSessionIndicators(res.new_session.tmux_session);
        setNotice(
          `Failover from ${res.previous_provider} to ${res.new_session.provider_name} (handoff: ${res.handoff_path}).`,
        );
        await reloadAll();
        setSessionLogs(await system.readSessionLogs(res.new_session.id, 100));
      },
    );
  }

  const ptyAttach = useCallback(
    (tmuxSession: string, cols: number, rows: number) =>
      system.ptyAttach(tmuxSession, cols, rows),
    [system],
  );
  const ptyWrite = useCallback(
    (tmuxSession: string, data: string) => {
      setWaitingBySession((prev) => {
        if (!(tmuxSession in prev)) return prev;
        const next = { ...prev };
        delete next[tmuxSession];
        return next;
      });
      return system.ptyWrite(tmuxSession, data);
    },
    [system],
  );
  const ptyResize = useCallback(
    (tmuxSession: string, cols: number, rows: number) =>
      system.ptyResize(tmuxSession, cols, rows),
    [system],
  );
  const ptyDetach = useCallback(
    (tmuxSession: string) => system.ptyDetach(tmuxSession),
    [system],
  );
  const openExternalUrl = useCallback(
    (url: string) => system.openExternalUrl(url),
    [system],
  );
  const writeClipboardText = useCallback(
    (text: string) => system.writeClipboardText(text),
    [system],
  );
  const ptySubscribeData = useCallback(
    (handler: (session: string, data: string) => void) =>
      system.onPtyData(handler),
    [system],
  );
  const subscribeFileDrop = useCallback(
    (handler: (event: FileDropEvent) => void) => system.onFileDrop(handler),
    [system],
  );
  const ptySubscribeExit = useCallback(
    (handler: (session: string) => void) => system.onPtyExit(handler),
    [system],
  );

  const ptyAttachSignin = useCallback(
    (providerId: string, cols: number, rows: number) =>
      system.ptyAttachSignin(providerId, cols, rows),
    [system],
  );

  async function recheckReadiness() {
    await runAction(async () => {
      const next = await system.checkProvidersReadiness();
      setReadiness(next);
      setNotice("Provider authentication status refreshed.");
    });
  }

  async function checkForUpdate() {
    await runBusyAction("update", "Checking for updates...", async () => {
      const info = await system.checkUpdate();
      setUpdateInfo(info);
      setNotice(
        info.available && info.latest_version
          ? `Kleiber v${info.latest_version} is available.`
          : `Kleiber v${info.current_version} is up to date.`,
      );
    });
  }

  async function installAvailableUpdate() {
    await runBusyAction(
      "update",
      "Downloading & installing update...",
      async () => {
        setInstallingUpdate(true);
        try {
          await system.installUpdate();
        } finally {
          setInstallingUpdate(false);
        }
      },
    );
  }

  async function openTmuxTerminal(tmuxSession: string) {
    await runAction(async () => {
      await system.tmuxOpenInTerminal(tmuxSession);
      setNotice(`Opened external terminal attached to ${tmuxSession}.`);
    });
  }

  function showMcpCatalog(mcpCatalog: AppSettings["mcpCatalog"]) {
    setSettings((prev) => (prev ? { ...prev, mcpCatalog } : prev));
    // The selected task's plan may now include or lose a server.
    setPlanAttempt((n) => n + 1);
  }

  async function saveSettings(next: AppSettings) {
    await runAction(async () => {
      const saved = await system.saveSettings(next);
      setSettings(saved);
      setHealth(await system.getHealth());
      setNotice("Settings saved to ~/.kleiber/config.json.");
      await reloadAll();
    });
  }

  async function syncQuotas() {
    await runBusyAction("sync_quotas", "Syncing live quotas...", async () => {
      const synced = await system.syncLiveQuotas();
      setQuotas(synced);
      setHealth(await system.getHealth());
      setNotice("Live quotas synced from connected CLIs.");
    });
  }

  async function resetQuota(providerId: string) {
    await runAction(async () => {
      await system.setProviderQuota(providerId, 100, 100);
      setHealth(await system.getHealth());
      setNotice(`Quotas reset to 100% for ${providerId}.`);
      await reloadAll();
    });
  }

  async function calibrateQuota(
    providerId: string,
    window5hPct: number,
    weeklyPct: number,
  ) {
    await runAction(async () => {
      await system.setProviderQuota(providerId, window5hPct, weeklyPct);
      setHealth(await system.getHealth());
      setNotice(
        `Synced ${providerId}: ${window5hPct}% (5h) · ${weeklyPct}% (weekly).`,
      );
      await reloadAll();
    });
  }

  async function bootstrapMemory(projectId: string) {
    await runAction(async () => {
      setMemory(await system.bootstrapMemory(projectId, true));
      setNotice("MEMORY.md auto-filled from repository and Kanban state.");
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

  async function migrateHandoffs(projectId: string) {
    await runAction(async () => {
      const moved = await system.migrateProjectHandoffs(projectId);
      setNotice(
        moved === 0
          ? "No legacy handoffs to migrate."
          : `Moved ${moved} handoff${moved === 1 ? "" : "s"} to ~/.kleiber/handoffs/.`,
      );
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
      await reloadAll();
    });
  }

  async function runBatch(request: BatchRunRequest) {
    await runBusyAction("batch", "Running autonomous batch...", async () => {
      setRunningBatch(true);
      try {
        const report = await system.runAutonomousBatch(request);
        setLastBatch(report);
        showWorktreeReleases(
          report.outcomes.flatMap((outcome) =>
            outcome.worktree_release ? [outcome.worktree_release] : [],
          ),
        );
        setNotice(
          `Autonomous batch complete: ${report.closed}/${report.attempted} closed green, ${report.blocked} escalated.`,
        );
        await reloadAll();
      } finally {
        setRunningBatch(false);
      }
    });
  }

  async function analyzeProposals() {
    await runAction(async () => {
      const created = await system.evaluateProposals();
      setNotice(`Telemetry analyzed: ${created.length} new proposal(s).`);
      await reloadAll();
    });
  }

  async function decideProposal(proposalId: string, approve: boolean) {
    await runAction(async () => {
      const updated = await system.decideProposal(proposalId, approve);
      setNotice(
        `Proposal "${updated.title}" ${approve ? "approved" : "dismissed"}.`,
      );
      await reloadAll();
    });
  }

  const activeProjectId =
    scope.kind === "project" ? scope.projectId : null;

  const activeProjectIdRef = useRef(activeProjectId);
  activeProjectIdRef.current = activeProjectId;

  /** Shows `thread` unless the operator has moved on to another project meanwhile. */
  const showLeadThread = useCallback((thread: LeadThread) => {
    if (activeProjectIdRef.current === thread.project_id) setLeadThread(thread);
  }, []);

  const reloadLeadContext = useCallback(
    async (projectId: string) => {
      const [thread, mem] = await Promise.all([
        system.readLeadThread(projectId).catch(() => null),
        system.readMemory(projectId).catch(() => null),
      ]);
      if (activeProjectIdRef.current !== projectId) return;
      setLeadThread(thread);
      // Never leave another project's memory on screen, where Save would misplace it.
      setMemory(mem);
    },
    [system],
  );

  useEffect(() => {
    if (!activeProjectId) return;
    void reloadLeadContext(activeProjectId);
  }, [activeProjectId, reloadLeadContext]);

  async function sendLeadMessage(
    message: string,
    leadProviderOverride?: string | null,
    attachmentPaths: string[] = [],
  ): Promise<boolean> {
    if (!activeProjectId) return false;
    const projectId = activeProjectId;
    setSendingLeadFor((prev) => [...prev, projectId]);
    setError(null);
    try {
      const response = await system.sendLeadMessage({
        project_id: projectId,
        message,
        provider_override: leadProviderOverride ?? null,
        attachment_paths: attachmentPaths,
      });
      showLeadThread(response.thread);
      showWorktreeReleases(response.worktree_releases);
      await reloadAll();
      await reloadGodMode();
      if (response.spawned_sessions.length > 0) {
        const first = response.spawned_sessions[0]!;
        if (activeProjectIdRef.current === projectId) {
          setActiveTaskId(first.task_id);
        }
        const isolated = response.spawned_sessions.filter(
          (s) => s.worktree_path,
        ).length;
        setNotice(
          `Project Lead spawned ${response.spawned_sessions.length} subagent terminal(s), ${isolated} in an isolated worktree.`,
        );
      } else if (response.failover_notice) {
        setNotice(response.failover_notice);
      }
      const problems = [...response.spawn_errors, ...response.action_errors];
      if (problems.length > 0) setError(problems.join(" · "));
      return true;
    } catch (err: unknown) {
      setError(extractErrorMessage(err, "Project Lead turn failed"));
      await reloadLeadContext(projectId);
      return false;
    } finally {
      setSendingLeadFor((prev) => prev.filter((id) => id !== projectId));
    }
  }

  async function failoverProjectLead(targetProviderId?: string | null) {
    if (!activeProjectId) return;
    setFailingOverLead(true);
    setError(null);
    try {
      const result = await system.failoverLead(
        activeProjectId,
        targetProviderId ?? null,
      );
      showLeadThread(result.thread);
      setNotice(
        `Project Lead switched to ${result.provider_name} (${result.model}) using local Markdown memory.`,
      );
    } catch (err: unknown) {
      setError(extractErrorMessage(err, "Project Lead failover failed"));
    } finally {
      setFailingOverLead(false);
    }
  }

  async function saveProjectLeadThread(markdown: string) {
    if (!activeProjectId) return;
    await runAction(async () => {
      const saved = await system.saveLeadThread(activeProjectId, markdown);
      showLeadThread(saved);
      setNotice("lead-thread.md saved.");
    });
  }

  async function reportSubagentToLead(
    taskId: string,
    sessionId: string | null,
    message: string,
  ) {
    if (!activeProjectId) return;
    await runAction(async () => {
      const updated = await system.reportSubagentToLead(
        activeProjectId,
        taskId,
        sessionId,
        message,
      );
      showLeadThread(updated);
      setNotice("Subagent update posted to the Project Lead thread.");
    });
  }

  const reloadGodMode = useCallback(async () => {
    setGodMode(await system.getGodModeOverview());
  }, [system]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    let active = true;
    reloadGodMode().catch(() => {
      // Non-blocking: God Mode stays shown as off until the backend answers.
    });
    void system
      .onGodModeChanged(() => {
        if (!active) return;
        void reloadGodMode().catch(() => {});
        void reloadAll().catch(() => {});
      })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [reloadAll, reloadGodMode, system]);

  async function runGodModeAction(action: () => Promise<string>) {
    try {
      setNotice(await action());
      await reloadGodMode();
      await reloadAll();
    } catch (err: unknown) {
      setError(extractErrorMessage(err, "God Mode action failed"));
    }
  }

  async function toggleGodMode(enabled: boolean) {
    await runGodModeAction(async () => {
      await system.setGodModeEnabled(enabled);
      return enabled
        ? "God Mode is on: ready tasks will run unattended."
        : "God Mode is off: running tasks finish, nothing new starts.";
    });
  }

  async function stopAllGodMode() {
    await runGodModeAction(async () => {
      const report = await system.stopAllGodMode();
      return `God Mode stopped: ${report.terminated_sessions.length} session(s) terminated.`;
    });
  }

  async function changeGodModeLimit(limit: number) {
    await runGodModeAction(async () => {
      const snapshot = await system.setGodModeLimit(limit);
      return `God Mode limit set to ${snapshot.max_concurrent} concurrent session(s).`;
    });
  }

  async function answerGodModeInput(requestId: string, answer: string) {
    await runGodModeAction(async () => {
      const request = await system.answerInputRequest(requestId, answer);
      const isLiveManual = (godMode?.manual_sessions ?? []).some(
        (m) => m.task_id === request.task_id,
      );
      return isLiveManual
        ? `Answer sent directly to the live terminal for ${request.task_id}.`
        : `Answer saved; ${request.task_id} is back in the God Mode queue.`;
    });
  }

  async function verifyManualSessionFromGodMode(sessionId: string) {
    await runGodModeAction(async () => {
      const outcome = await system.verifySessionGate(sessionId);
      showWorktreeReleases(outcome.worktree_releases);
      return outcome.task_closed
        ? `Gate passed: ${outcome.task_id} marked Done and session closed.`
        : `Gate verdict (${outcome.evaluation.verdict}): ${outcome.task_id} remains open.`;
    });
  }

  async function markTaskDoneFromGodMode(taskId: string) {
    await runGodModeAction(async () => {
      const outcome = await system.moveTask(taskId, "done");
      showWorktreeReleases(outcome.worktree_releases);
      return `Task ${taskId} marked Done and live session closed.`;
    });
  }

  async function suspendManualSessionFromGodMode(sessionId: string) {
    await runGodModeAction(async () => {
      const session = await system.suspendGodModeSession(sessionId);
      return `Session suspended for ${session.task_id}; click Resume later to continue.`;
    });
  }

  async function suspendAllIdleManualSessions() {
    await runGodModeAction(async () => {
      const idle = (godMode?.manual_sessions ?? []).filter(
        (m) => !m.occupies_slot,
      );
      for (const session of idle) {
        await system.suspendGodModeSession(session.session_id);
      }
      return `Suspended ${idle.length} idle manual session(s); click Resume anytime to continue.`;
    });
  }

  /** Re-queues every quota-paused Inbox item, whether God Mode or a batch paused it. */
  async function requeueQuotaPausedTasks() {
    await runGodModeAction(async () => {
      const paused = unifiedInboxItems.filter((i) => i.category === "quota");
      for (const item of paused) {
        if (item.inputRequest) {
          await system.answerInputRequest(
            item.inputRequest.id,
            "Quota restored; re-queued for God Mode.",
          );
        } else {
          await system.unblockTask(item.task.id);
        }
      }
      return `Re-queued ${paused.length} quota-paused task(s).`;
    });
  }

  async function requeueExhaustedGodModeInputs() {
    await runGodModeAction(async () => {
      const exhausted = (godMode?.waiting ?? []).filter(
        (r) => r.kind === "providers_exhausted",
      );
      for (const req of exhausted) {
        await system.answerInputRequest(
          req.id,
          "Quota restored; re-queued for God Mode.",
        );
      }
      return `Re-queued ${exhausted.length} quota-paused task(s).`;
    });
  }

  async function toggleProjectGodModeExcluded(
    projectId: string,
    excluded: boolean,
  ) {
    await runGodModeAction(async () => {
      await system.setProjectGodModeExcluded(projectId, excluded);
      const name = projects.find((p) => p.id === projectId)?.name ?? projectId;
      return excluded
        ? `${name} is excluded from God Mode; a running session finishes first.`
        : `${name} is back in God Mode.`;
    });
  }

  async function handlePaletteSelect(item: PaletteItem) {
    setPaletteOpen(false);
    switch (item.kind) {
      case "navigate":
        if (item.targetId === "shortcuts") {
          setShortcutsOpen(true);
        } else if (item.targetId === "toggle_sidebar") {
          setSidebarHidden((hidden) => !hidden);
        } else if (item.targetId === "toggle_projects_rail") {
          change((l) => toggleCollapsed(l, "projectsSidebar"));
        } else if (item.targetId === "toggle_agents_rail") {
          change((l) => toggleCollapsed(l, "agentsColumn"));
        } else if (item.targetId === "reset_layout") {
          change((l) =>
            resetPanelWidth(
              resetPanelWidth(l, "projectsSidebar"),
              "agentsColumn",
            ),
          );
        } else if (item.targetId === "settings") {
          setSettingsOpen(true);
        } else if (item.targetId === "new_workspace") {
          setRegisterModalOpen(true);
        } else if (
          item.targetId === "decisions" ||
          item.targetId === "ready" ||
          item.targetId === "insights" ||
          item.targetId === "god_mode"
        ) {
          setScope({ kind: item.targetId });
        }
        break;
      case "select_project":
        setScope({ kind: "project", projectId: item.targetId });
        setListTab("now");
        break;
      case "start_task":
        openInTerminal(item.targetId);
        break;
      case "god_mode":
        if (item.targetId === "stop_all") {
          await stopAllGodMode();
        } else {
          await toggleGodMode(item.targetId === "enable");
        }
        break;
      case "inspect_session": {
        const found = sessions.find((s) => s.id === item.targetId);
        if (found) openInTerminal(found.task_id, found.id);
        break;
      }
    }
  }

  const scopeTitle =
    scope.kind === "project"
      ? (projects.find((p) => p.id === scope.projectId)?.name ?? "Workspace")
      : scope.kind === "decisions"
        ? "Decisions"
        : scope.kind === "ready"
          ? "Ready Queue"
          : scope.kind === "god_mode"
            ? "God Mode"
            : "Orchestrator & Insights";

  const activeScopeProjectId =
    scope.kind === "project"
      ? scope.projectId
      : (activeRow?.task.project_id ?? projects[0]?.id ?? null);

  const stageProjectId =
    activeRow?.task.project_id ??
    (scope.kind === "project" ? scope.projectId : null);
  const stageProject =
    projects.find((p) => p.id === stageProjectId) ?? null;

  const liveSessionTabs = useMemo(
    () =>
      buildProjectLiveSessionTabs(
        stageProjectId,
        tasks,
        sessions,
        waitingBySession,
        exitedBySession,
      ),
    [exitedBySession, sessions, stageProjectId, tasks, waitingBySession],
  );

  const sharedWorkspaceNotice = useMemo(
    () =>
      buildSharedWorkspaceNotice(stageProject, selectedTaskId, sessions),
    [selectedTaskId, sessions, stageProject],
  );

  /** Selects a task's latest session, or an exact one, and brings its terminal into view. */
  function openInTerminal(taskId: string, sessionId: string | null = null) {
    const target = tasks.find((t) => t.id === taskId);
    if (!target) return;
    const visibleInReady =
      scope.kind === "ready" && visibleRows.some((r) => r.task.id === taskId);
    if (!visibleInReady) {
      setScope({ kind: "project", projectId: target.project_id });
    }
    setListTab(target.status === "done" ? "done" : "now");
    setActiveTaskId(taskId);
    setPickedSessionId(sessionId);
    setInspectorTab("terminal");
    setInspectorOpen(true);
  }

  const sidebarProjects = [...focused, ...parked].map((item) => item.project);

  /** Takes the keyboard away from the terminal before a dialog covers it. */
  function releaseFocus() {
    (document.activeElement as HTMLElement | null)?.blur();
  }

  function closeTopDialog(): boolean {
    if (shortcutsOpen) setShortcutsOpen(false);
    else if (paletteOpen) setPaletteOpen(false);
    else if (drawerProjectId) setDrawerProjectId(null);
    else if (newTaskModalOpen) setNewTaskModalOpen(false);
    else if (registerModalOpen) setRegisterModalOpen(false);
    else if (settingsOpen) setSettingsOpen(false);
    else return false;
    return true;
  }

  function closeActiveTab() {
    const tab = liveSessionTabs.find(
      (t) => t.sessionId === activeRow?.latestSession?.id,
    );
    if (!tab) return;
    if (tab.state === "exited") {
      clearExitedIndicator(tab.tmuxSession);
    } else {
      setNotice("Session is still running. Use Mark Done to close it.");
    }
  }

  function selectTabAt(index: number | null) {
    const tab = index === null ? undefined : liveSessionTabs[index];
    if (tab) openInTerminal(tab.taskId);
  }

  function runShortcut(action: ShortcutAction) {
    switch (action.type) {
      case "toggle_palette":
        setShortcutsOpen(false);
        setPaletteOpen((open) => !open);
        return;
      case "toggle_settings":
        releaseFocus();
        setSettingsOpen((open) => !open);
        return;
      case "toggle_shortcuts":
        releaseFocus();
        setPaletteOpen(false);
        setShortcutsOpen((open) => !open);
        return;
      case "close_tab":
        if (!closeTopDialog()) closeActiveTab();
        return;
    }
    const dialogOpen =
      shortcutsOpen ||
      paletteOpen ||
      settingsOpen ||
      registerModalOpen ||
      newTaskModalOpen ||
      drawerProjectId !== null;
    if (dialogOpen || busyState) return;

    switch (action.type) {
      case "select_tab":
        selectTabAt(action.index);
        return;
      case "cycle_tab":
        selectTabAt(
          cycleIndex(
            liveSessionTabs.findIndex(
              (t) => t.sessionId === activeRow?.latestSession?.id,
            ),
            action.step,
            liveSessionTabs.length,
          ),
        );
        return;
      case "new_tab":
        if (resolveNewTabIntent(activeRow, stageProjectId) === "launch") {
          setInspectorTab("terminal");
          setInspectorOpen(true);
          void launchSession();
        } else {
          releaseFocus();
          setNewTaskModalOpen(true);
        }
        return;
      case "toggle_sidebar":
        setSidebarHidden((hidden) => !hidden);
        return;
    }
  }
  shortcutRef.current = runShortcut;

  const drawerProject =
    projects.find((p) => p.id === drawerProjectId) ?? null;

  const unifiedInboxItems = useMemo(
    () => buildUnifiedInbox(
        tasks,
        projects,
        sessions,
        openInputRequests,
        waitingBySession,
      ),
    [openInputRequests, projects, sessions, tasks, waitingBySession],
  );
  const decisionCount = unifiedInboxItems.length;
  const readyCount = tasks.filter(
    (t) => t.status === "todo" || t.status === "in_progress",
  ).length;
  const pendingProposalCount = (telemetry?.proposals ?? []).filter(
    (p) => p.status === "pending",
  ).length;
  const currentProject =
    scope.kind === "project"
      ? (projects.find((p) => p.id === scope.projectId) ?? null)
      : null;

  const showSidebar = !sidebarHidden;
  const showAgents = !isWideScope(scope);
  const sidebarEdge = showSidebar ? panelWidth(layout, "projectsSidebar") : 0;
  const agentsEdge = sidebarEdge + panelWidth(layout, "agentsColumn");

  return (
    <TerminalAppearanceContext.Provider value={appearance.terminal}>
      <div
        className={`${
          isWideScope(scope) ? "kleiber-shell-wide" : "kleiber-shell"
        }${sidebarHidden ? " kleiber-shell-no-sidebar" : ""}`}
        style={{
          gridTemplateColumns: shellGridColumns(layout, {
            showSidebar,
            showAgents,
          }),
        }}
      >
        {!sidebarHidden && (
          <Sidebar
            version={health?.version ?? null}
            focused={focused}
            parked={parked}
            totalProjects={projects.length}
            scope={scope}
            decisionCount={decisionCount}
            readyCount={readyCount}
            pendingProposalCount={pendingProposalCount}
            godMode={buildGodModeIndicator(godMode?.snapshot ?? null)}
            godModeWaitingCount={godMode?.waiting.length ?? 0}
            providers={health?.configured_providers ?? []}
            quotas={quotas}
            readiness={readiness}
            updateInfo={updateInfo}
            installingUpdate={installingUpdate}
            busyKey={busyState?.key ?? null}
            collapsed={layout.projectsSidebar.collapsed}
            onToggleCollapsed={() =>
              change((l) => toggleCollapsed(l, "projectsSidebar"))
            }
            onSelectScope={(next) => {
              setScope(next);
              setListTab("now");
            }}
            onOpenCommandPalette={() => setPaletteOpen(true)}
            onOpenRegisterProject={() => setRegisterModalOpen(true)}
            onOpenSettings={() => setSettingsOpen(true)}
            onInstallUpdate={() => void installAvailableUpdate()}
            onSyncQuotas={() => void syncQuotas()}
            onResetQuota={resetQuota}
          />
        )}

        {scope.kind === "god_mode" ? (
          <GodModeView
            overview={godMode}
            projects={projects}
            tasks={tasks}
            onToggle={toggleGodMode}
            onStopAll={stopAllGodMode}
            onChangeLimit={changeGodModeLimit}
            onAnswer={answerGodModeInput}
            onToggleProjectExcluded={toggleProjectGodModeExcluded}
            onVerifyManualSession={verifyManualSessionFromGodMode}
            onMarkTaskDone={markTaskDoneFromGodMode}
            onSuspendManualSession={suspendManualSessionFromGodMode}
            onSuspendAllIdle={suspendAllIdleManualSessions}
            onRequeueExhausted={requeueExhaustedGodModeInputs}
            onReadSessionLogs={(sessionId) =>
              system.readSessionLogs(sessionId, 120)
            }
            onOpenTask={(projectId, taskId) => {
              setScope({ kind: "project", projectId });
              setListTab("now");
              setActiveTaskId(taskId);
              setInspectorTab("terminal");
              setInspectorOpen(true);
            }}
          />
        ) : scope.kind === "decisions" ? (
          <InboxView
            items={unifiedInboxItems}
            onAnswerInput={answerGodModeInput}
            onUnblockTask={unblockTask}
            onMarkDone={markTaskDoneFromGodMode}
            onRequeueExhausted={requeueQuotaPausedTasks}
            onOpenInProject={(_projectId, taskId) => {
              openInTerminal(taskId);
              setInspectorTab("terminal");
              setInspectorOpen(true);
            }}
          />
        ) : scope.kind === "insights" ? (
          <OrchestratorView
            projects={projects}
            overview={telemetry}
            lastBatch={lastBatch}
            runningBatch={runningBatch}
            onRunBatch={runBatch}
            onAnalyzeProposals={analyzeProposals}
            onDecideProposal={decideProposal}
          />
        ) : currentProject ? (
          <ProjectWorkspace
            project={currentProject}
            leadThread={
              leadThread?.project_id === currentProject.id ? leadThread : null
            }
            memory={memory?.project_id === currentProject.id ? memory : null}
            tasks={tasks}
            nowRows={nowRows}
            doneRows={doneRows}
            activeRow={stageRow}
            sessions={sessions}
            openInputRequests={openInputRequests}
            providers={health?.configured_providers ?? []}
            godMode={buildGodModeIndicator(godMode?.snapshot ?? null)}
            inspectorTab={inspectorTab}
            inspectorOpen={inspectorOpen}
            sendingLead={sendingLeadFor.includes(currentProject.id)}
            failingOverLead={failingOverLead}
            launchPlan={launchPlan}
            planError={planError}
            onRetryPlan={() => setPlanAttempt((n) => n + 1)}
            viewingEarlierSession={earlierSession !== null}
            onShowLatestSession={() => setPickedSessionId(null)}
            onChangeRhythm={setRhythm}
            onReorderTask={reorderTask}
            preferredTerminal={settings?.preferredTerminal ?? "auto"}
            effectiveTheme={effectiveTheme}
            rhythm={rhythm}
            providerOverride={providerOverride}
            capabilitiesText={capabilitiesText}
            launching={launching}
            busyKey={busyState?.key ?? null}
            busyLabel={busyState?.label ?? null}
            sessionLogs={sessionLogs}
            liveSessionTabs={liveSessionTabs}
            sharedWorkspaceNotice={sharedWorkspaceNotice}
            waitingForInputReason={
              activeRow?.latestSession?.tmux_session
                ? (waitingBySession[activeRow.latestSession.tmux_session] ??
                  null)
                : null
            }
            lastVerification={lastVerification}
            onChangeInspectorTab={setInspectorTab}
            onToggleInspectorOpen={() => setInspectorOpen((v) => !v)}
            onSelectTask={(taskId, openTerminal) => {
              if (openTerminal) openInTerminal(taskId);
              else setActiveTaskId(taskId);
            }}
            onSendLeadMessage={sendLeadMessage}
            onFailoverLead={failoverProjectLead}
            onSaveLeadThread={saveProjectLeadThread}
            onPickLeadImages={() => system.pickImageFiles()}
            onReportSubagentToLead={reportSubagentToLead}
            onAnswerInputRequest={answerGodModeInput}
            onOpenNewTask={() => setNewTaskModalOpen(true)}
            onOpenAutopilot={() => setScope({ kind: "god_mode" })}
            onBootstrapMemory={bootstrapMemory}
            onSaveMemory={saveMemory}
            onChangePhase={changePhase}
            onOpenWorkspaceDrawer={() =>
              void openWorkspaceDrawer(currentProject.id)
            }
            onSelectLiveTab={(tab) => openInTerminal(tab.taskId)}
            onChangeProviderOverride={setProviderOverride}
            onChangeCapabilities={setCapabilitiesText}
            onLaunchSession={launchSession}
            onResumeSession={resumeSession}
            onUnblockTask={unblockTask}
            onBlockTask={blockTask}
            onMarkDone={async (taskId) => {
              await markDone(taskId);
              await reloadLeadContext(currentProject.id);
            }}
            onVerifyGate={async (sessionId) => {
              await verifySessionGate(sessionId);
              await reloadLeadContext(currentProject.id);
            }}
            onFailoverSession={failoverSession}
            onOpenTmuxTerminal={openTmuxTerminal}
            onPtyAttach={ptyAttach}
            onPtyWrite={ptyWrite}
            onPtyResize={ptyResize}
            onPtyDetach={ptyDetach}
            onOpenUrl={openExternalUrl}
            onCopyText={writeClipboardText}
            onPtySubscribeData={ptySubscribeData}
            onPtySubscribeExit={ptySubscribeExit}
            onSubscribeFileDrop={subscribeFileDrop}
            onLoadAttachmentPreview={loadAttachmentPreview}
            onRemoveAttachment={removeAttachment}
            onDeleteTask={deleteTask}
          />
        ) : (
          <>
            <TaskListPane
              scopeTitle={scopeTitle}
              showWorkspaceTools={Boolean(activeScopeProjectId)}
              rhythm={rhythm}
              tab={listTab}
              nowRows={nowRows}
              doneRows={doneRows}
              activeTaskId={selectedTaskId}
              collapsed={layout.agentsColumn.collapsed}
              onToggleCollapsed={() =>
                change((l) => toggleCollapsed(l, "agentsColumn"))
              }
              onChangeRhythm={setRhythm}
              onChangeTab={setListTab}
              onSelectTask={(id) => {
                setActiveTaskId(id);
                setPickedSessionId(null);
              }}
              onReorderTask={reorderTask}
              onOpenNewTask={() => setNewTaskModalOpen(true)}
              onOpenWorkspaceDrawer={() => {
                if (activeScopeProjectId) {
                  void openWorkspaceDrawer(activeScopeProjectId);
                }
              }}
            />

            <ConductorStage
              row={stageRow}
              launchPlan={launchPlan}
              planError={planError}
              onRetryPlan={() => setPlanAttempt((n) => n + 1)}
              viewingEarlierSession={earlierSession !== null}
              onShowLatestSession={() => setPickedSessionId(null)}
              providers={health?.configured_providers ?? []}
              preferredTerminal={settings?.preferredTerminal ?? "auto"}
              effectiveTheme={effectiveTheme}
              rhythm={rhythm}
              providerOverride={providerOverride}
              capabilitiesText={capabilitiesText}
              launching={launching}
              busyKey={busyState?.key ?? null}
              busyLabel={busyState?.label ?? null}
              sessionLogs={sessionLogs}
              liveSessionTabs={liveSessionTabs}
              sharedWorkspaceNotice={sharedWorkspaceNotice}
              waitingForInputReason={
                activeRow?.latestSession?.tmux_session
                  ? (waitingBySession[activeRow.latestSession.tmux_session] ??
                    null)
                  : null
              }
              lastVerification={lastVerification}
              openInputRequest={
                activeRow
                  ? (openInputRequests.find(
                      (r) => r.task_id === activeRow.task.id,
                    ) ?? null)
                  : null
              }
              onAnswerInputRequest={answerGodModeInput}
              onSelectLiveTab={(tab) => openInTerminal(tab.taskId)}
              onChangeProviderOverride={setProviderOverride}
              onChangeCapabilities={setCapabilitiesText}
              onLaunchSession={launchSession}
              onResumeSession={resumeSession}
              onUnblockTask={unblockTask}
              onBlockTask={blockTask}
              onMarkDone={markDone}
              onVerifyGate={verifySessionGate}
              onFailoverSession={failoverSession}
              onOpenTmuxTerminal={openTmuxTerminal}
              onPtyAttach={ptyAttach}
              onPtyWrite={ptyWrite}
              onPtyResize={ptyResize}
              onPtyDetach={ptyDetach}
              onOpenUrl={openExternalUrl}
              onCopyText={writeClipboardText}
              onPtySubscribeData={ptySubscribeData}
              onPtySubscribeExit={ptySubscribeExit}
            onSubscribeFileDrop={subscribeFileDrop}
              onLoadAttachmentPreview={loadAttachmentPreview}
              onRemoveAttachment={removeAttachment}
              onDeleteTask={deleteTask}
              onOpenWorkspaceMemory={() => {
                if (activeScopeProjectId) {
                  void openWorkspaceDrawer(activeScopeProjectId);
                }
              }}
            />
          </>
        )}

        {(error || notice || worktreeNotice.length > 0) && (
          <div className="pointer-events-none fixed bottom-4 right-5 z-40 flex max-w-md flex-col gap-2">
            {error && (
              <div
                role="alert"
                className="pointer-events-auto flex items-start justify-between gap-3 rounded-[8px] border border-[var(--amber)]/40 bg-[var(--bg-emblem)] px-3.5 py-2.5 text-ui-12 text-[var(--amber)] shadow-xl"
              >
                <span className="leading-snug">{error}</span>
                <button
                  type="button"
                  aria-label="Dismiss error"
                  onClick={() => setError(null)}
                  className="shrink-0 rounded px-1 text-ui-13 leading-none text-[var(--amber)]/75 transition hover:bg-[var(--bg-hover)] hover:text-[var(--amber)]"
                >
                  ×
                </button>
              </div>
            )}
            {worktreeNotice.length > 0 && (
              <div
                role="status"
                className="pointer-events-auto flex items-start justify-between gap-3 rounded-[8px] border border-[var(--amber)]/40 bg-[var(--bg-emblem)] px-3.5 py-2.5 text-ui-12 text-[var(--amber)] shadow-xl"
              >
                <div className="min-w-0 break-words leading-snug">
                  {worktreeNotice.map((message) => (
                    <p key={message}>{message}</p>
                  ))}
                </div>
                <button
                  type="button"
                  aria-label="Dismiss worktree notice"
                  onClick={() => setWorktreeNotice([])}
                  className="shrink-0 rounded px-1 text-ui-13 leading-none text-[var(--amber)] transition hover:bg-[var(--bg-hover)]"
                >
                  ×
                </button>
              </div>
            )}
            {notice && (
              <div
                role="status"
                className="pointer-events-auto flex items-start justify-between gap-3 rounded-[8px] border border-[var(--green)]/40 bg-[var(--bg-emblem)] px-3.5 py-2.5 text-ui-12 text-[var(--green)] shadow-xl"
              >
                <span className="leading-snug">{notice}</span>
                <button
                  type="button"
                  aria-label="Dismiss notice"
                  onClick={() => setNotice(null)}
                  className="shrink-0 rounded px-1 text-ui-13 leading-none text-[var(--green)]/75 transition hover:bg-[var(--bg-hover)] hover:text-[var(--green)]"
                >
                  ×
                </button>
              </div>
            )}
          </div>
        )}

        {settingsOpen && settings && (
          <SettingsModal
            settings={settings}
            appearance={appearance}
            onChangeAppearance={updateAppearance}
            onListFonts={listSystemFonts}
            quotas={quotas}
            readiness={readiness}
            appVersion={health?.version ?? null}
            updateInfo={updateInfo}
            installingUpdate={installingUpdate}
            effectiveTheme={effectiveTheme}
            onSave={saveSettings}
            onCalibrateQuota={calibrateQuota}
            onRecheckReadiness={recheckReadiness}
            onCheckUpdate={checkForUpdate}
            onInstallUpdate={installAvailableUpdate}
            onPtyAttachSignin={ptyAttachSignin}
            onPtyWrite={ptyWrite}
            onPtyResize={ptyResize}
            onPtyDetach={ptyDetach}
            onOpenUrl={openExternalUrl}
            onCopyText={writeClipboardText}
            onPtySubscribeData={ptySubscribeData}
            onPtySubscribeExit={ptySubscribeExit}
            onSubscribeFileDrop={subscribeFileDrop}
            onRegisterMcpServer={async (server) =>
              showMcpCatalog(await system.registerMcpServer(server))
            }
            onRemoveMcpServer={async (name) =>
              showMcpCatalog(await system.removeMcpServer(name))
            }
            onPreviewConventions={() => system.previewConventions()}
            onRefreshConventions={(ids) => system.refreshConventions(ids)}
            onClose={() => setSettingsOpen(false)}
          />
        )}

        {showSidebar && !layout.projectsSidebar.collapsed && (
          <div className="kleiber-resize-slot" style={{ left: sidebarEdge }}>
            <ResizeHandle
              label="Resize projects sidebar"
              value={layout.projectsSidebar.width}
              min={PANEL_LIMITS.projectsSidebar.min}
              max={PANEL_LIMITS.projectsSidebar.max}
              onResize={(width) => preview("projectsSidebar", width)}
              onCommit={commit}
              onReset={() => change((l) => resetPanelWidth(l, "projectsSidebar"))}
            />
          </div>
        )}
        {showAgents && !layout.agentsColumn.collapsed && (
          <div className="kleiber-resize-slot" style={{ left: agentsEdge }}>
            <ResizeHandle
              label="Resize agents column"
              value={layout.agentsColumn.width}
              min={PANEL_LIMITS.agentsColumn.min}
              max={PANEL_LIMITS.agentsColumn.max}
              onResize={(width) => preview("agentsColumn", width)}
              onCommit={commit}
              onReset={() => change((l) => resetPanelWidth(l, "agentsColumn"))}
            />
          </div>
        )}

        {registerModalOpen && (
          <NewWorkspaceModal
            projects={projects}
            defaultWorkspacesDir={settings?.defaultWorkspacesDir ?? null}
            onOnboard={onboardWorkspace}
            onPickDirectory={pickWorkspaceDirectory}
            onSubscribeProgress={subscribeOnboardingProgress}
            onOpenProject={(projectId) => {
              setScope({ kind: "project", projectId });
              setListTab("now");
            }}
            onClose={() => setRegisterModalOpen(false)}
          />
        )}

        {newTaskModalOpen && (
          <NewTaskModal
            projects={projects}
            providers={health?.configured_providers ?? []}
            defaultProjectId={activeScopeProjectId ?? ""}
            onCreate={createTask}
            onSubscribeFileDrop={subscribeFileDrop}
            onPreviewImages={previewImages}
            onPickImages={pickImages}
            onTriageTurn={triageTaskTurn}
            onStartScopedTask={startSpecificTask}
            onClose={() => setNewTaskModalOpen(false)}
          />
        )}

        {drawerProject && (
          <WorkspaceDrawer
            project={drawerProject}
            memory={memory}
            onChangePhase={changePhase}
            onBootstrapMemory={bootstrapMemory}
            onSaveMemory={saveMemory}
            onExportKanban={exportKanban}
            onSyncSkills={syncSkills}
            onMigrateHandoffs={migrateHandoffs}
            onImportTasks={importTasks}
            onClose={() => setDrawerProjectId(null)}
          />
        )}

        {busyState && (
          <div
            data-testid="busy-overlay"
            role="status"
            aria-live="polite"
            aria-busy="true"
            className="fixed inset-0 z-50 flex cursor-wait items-center justify-center bg-black/25 backdrop-blur-[1px]"
          >
            <div className="flex items-center gap-3 rounded-[10px] border border-[var(--border-hover)] bg-[var(--bg-emblem)] px-5 py-3.5 shadow-2xl">
              <span className="text-[var(--blue)]">
                <Spinner size="md" />
              </span>
              <div>
                <p className="text-ui-13 font-semibold text-[var(--ink-primary)]">
                  {busyState.label}
                </p>
                <p className="text-ui-11 text-[var(--ink-muted)]">
                  Please wait until the operation finishes.
                </p>
              </div>
            </div>
          </div>
        )}

        {shortcutsOpen && (
          <KeyboardShortcutsModal onClose={() => setShortcutsOpen(false)} />
        )}

        {paletteOpen && (
          <CommandPalette
            items={buildPaletteItems(
              sidebarProjects,
              tasks,
              sessions,
              godMode?.snapshot ?? null,
            )}
            onSelect={handlePaletteSelect}
            onClose={() => setPaletteOpen(false)}
          />
        )}
      </div>
    </TerminalAppearanceContext.Provider>
  );
}
