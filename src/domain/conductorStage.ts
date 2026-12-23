import type { InputRequest } from "./godMode";
import type { ProviderKind, TaskComplexity } from "./health";
import { describeCompletion, type Project, type Task } from "./portfolio";
import type { SessionRecord } from "./session";

export type SidebarScope =
  | { kind: "project"; projectId: string }
  | { kind: "decisions" }
  | { kind: "ready" }
  | { kind: "insights" }
  | { kind: "god_mode" };

/** Full-width scopes that replace the legacy 3-column task list + stage layout. */
export function isWideScope(scope: SidebarScope): boolean {
  return (
    scope.kind === "project" ||
    scope.kind === "decisions" ||
    scope.kind === "insights" ||
    scope.kind === "god_mode"
  );
}

export type TaskListTab = "now" | "done";

export type TaskVisualTone =
  | "blocked"
  | "error"
  | "quota"
  | "running"
  | "verified"
  | "ready";

export type BlockerCategory = "decision" | "gate_failed" | "quota" | "manual";

export interface WorktreeSummary {
  branch: string;
  path: string;
}

/** Extracts the isolated worktree branch name from a session record, when present. */
export function describeSessionWorktree(
  session: SessionRecord | null,
): WorktreeSummary | null {
  const path = session?.worktree_path?.trim();
  if (!path) return null;
  const segments = path.replace(/\\/g, "/").split("/").filter(Boolean);
  const leaf = segments[segments.length - 1] ?? path;
  return { branch: `kleiber/${leaf}`, path };
}

export function classifyInputRequest(request: InputRequest): BlockerCategory {
  if (request.kind === "retry_cap_reached") {
    const question = request.question.toLowerCase();
    if (question.includes("no enabled provider has remaining quota")) {
      return "quota";
    }
    // The session never got as far as running the gate.
    return question.startsWith("session failed:") ? "decision" : "gate_failed";
  }
  if (request.kind === "providers_exhausted") return "quota";
  return "decision";
}

/** Distinguishes manual decisions, God Mode questions, gate failures, and quota pauses. */
export function classifyTaskBlocker(
  task: Task,
  openInputRequests: InputRequest[] = [],
): BlockerCategory | null {
  if (task.status !== "awaiting_decision") return null;
  const open = openInputRequests.find(
    (r) => r.task_id === task.id && r.answer === null,
  );
  if (open) return classifyInputRequest(open);
  const text = (task.blocked_by ?? "").toLowerCase();
  if (
    text.includes("verification gate failed") ||
    text.includes("verification failed:") ||
    text.includes("retry cap reached") ||
    text.includes(".gate failed")
  ) {
    return "gate_failed";
  }
  if (
    text.includes("providers exhausted") ||
    text.includes("out of quota") ||
    text.includes("rate limit")
  ) {
    return "quota";
  }
  return "manual";
}

export interface ProjectListMetrics {
  project: Project;
  openCount: number;
  blockedCount: number;
  runningCount: number;
  dotTone: "amber" | "blue" | "green" | "muted";
}

export interface TaskRowPresentation {
  task: Task;
  projectName: string;
  tone: TaskVisualTone;
  statusLabel: string;
  modelTag: string;
  latestSession: SessionRecord | null;
}

export type LiveSessionTabState = "live" | "needs_input" | "exited";

export interface LiveSessionTab {
  sessionId: string;
  tmuxSession: string;
  projectId: string;
  taskId: string;
  taskTitle: string;
  providerLabel: string;
  model: string;
  state: LiveSessionTabState;
  waitingReason: string | null;
}

export interface SharedWorkspaceNotice {
  activeCount: number;
  projectName: string;
  hasOrchestratorRunning: boolean;
  /** True when the next session runs in its own git worktree instead of sharing the tree. */
  isolatedWorktree: boolean;
  message: string;
}

export function partitionProjects(
  projects: Project[],
  tasks: Task[],
  sessions: SessionRecord[],
): {
  focused: ProjectListMetrics[];
  parked: ProjectListMetrics[];
} {
  const buildMetrics = (project: Project): ProjectListMetrics => {
    const projectTasks = tasks.filter((t) => t.project_id === project.id);
    const blockedCount = projectTasks.filter(
      (t) => t.status === "awaiting_decision",
    ).length;
    const openCount = projectTasks.filter((t) => t.status !== "done").length;
    const runningCount = sessions.filter(
      (s) => s.project_id === project.id && s.status === "running",
    ).length;

    const dotTone =
      blockedCount > 0
        ? "amber"
        : runningCount > 0
          ? "blue"
          : openCount > 0
            ? "green"
            : "muted";

    return {
      project,
      openCount,
      blockedCount,
      runningCount,
      dotTone,
    };
  };

  return {
    focused: projects
      .filter((p) => p.phase === "prioritized")
      .map(buildMetrics),
    parked: projects
      .filter((p) => p.phase !== "prioritized")
      .map(buildMetrics),
  };
}

export function filterTasksForScope(
  tasks: Task[],
  scope: SidebarScope,
): Task[] {
  switch (scope.kind) {
    case "project":
      return tasks.filter((t) => t.project_id === scope.projectId);
    case "decisions":
      return tasks.filter((t) => t.status === "awaiting_decision");
    case "ready":
      return tasks.filter(
        (t) => t.status === "todo" || t.status === "in_progress",
      );
    case "insights":
    case "god_mode":
      return [];
  }
}

export function splitNowAndDone(tasks: Task[]): { now: Task[]; done: Task[] } {
  const statusWeight = (status: Task["status"]): number => {
    switch (status) {
      case "awaiting_decision":
        return 0;
      case "in_progress":
        return 1;
      case "verification":
        return 2;
      case "todo":
        return 3;
      case "backlog":
        return 4;
      case "done":
        return 5;
    }
  };

  const now = tasks
    .filter((t) => t.status !== "done")
    .sort((a, b) => statusWeight(a.status) - statusWeight(b.status));
  const done = tasks.filter((t) => t.status === "done");
  return { now, done };
}

export function formatTierBadge(complexity: TaskComplexity): string {
  switch (complexity) {
    case "light":
      return "LIGHT";
    case "standard":
      return "STD";
    case "deep":
      return "DEEP";
  }
}

function providerBadge(session: SessionRecord): string {
  switch (session.provider_kind) {
    case "claude_cli":
      return "CLAUDE-CODE";
    case "codex_cli":
      return "CODEX";
    case "agy_cli":
      return "ANTIGRAVITY";
    default:
      return (session.provider_name.split(" (")[0] ?? "").toUpperCase();
  }
}

/** Describes the MCP servers of a planned or recorded session without inventing a count. */
export function describeMcpSelection(
  providerKind: ProviderKind,
  selected: string[],
): { label: string; detail: string } {
  if (providerKind === "agy_cli") {
    return {
      label: "agy MCP config",
      detail:
        "Antigravity loads the MCP servers enabled in its own configuration.",
    };
  }
  return {
    label: `${selected.length} MCP`,
    detail:
      selected.length > 0
        ? `Selected MCPs: ${selected.join(", ")}`
        : "No MCP servers selected",
  };
}

export function buildTaskRowPresentation(
  task: Task,
  projects: Project[],
  sessions: SessionRecord[],
  openInputRequests: InputRequest[] = [],
): TaskRowPresentation {
  const projectName =
    projects.find((p) => p.id === task.project_id)?.name ?? task.project_id;
  const matchingSessions = sessions
    .filter((s) => s.task_id === task.id)
    .sort((a, b) => b.started_at_unix - a.started_at_unix);
  const latestSession = matchingSessions[0] ?? null;

  let tone: TaskVisualTone = "ready";
  let statusLabel = "Ready";
  if (task.status === "awaiting_decision") {
    const category = classifyTaskBlocker(task, openInputRequests);
    if (category === "gate_failed") {
      tone = "error";
      statusLabel = "Blocked · .gate red";
    } else if (category === "quota") {
      tone = "quota";
      statusLabel = "Paused · Quota";
    } else if (category === "decision") {
      tone = "blocked";
      statusLabel = "Needs input · God Mode";
    } else {
      tone = "blocked";
      statusLabel = "Blocked · Decision";
    }
  } else if (task.status === "in_progress" || latestSession?.status === "running") {
    tone = "running";
    statusLabel = latestSession?.tmux_session
      ? "In Progress · tmux"
      : "In Progress";
  } else if (task.status === "done") {
    const completion = describeCompletion(task);
    tone = completion.gatePassed ? "verified" : "ready";
    statusLabel = completion.label;
  } else if (task.status === "verification") {
    tone = "blocked";
    statusLabel = "Gate · Verification";
  } else if (task.status === "backlog") {
    tone = "ready";
    statusLabel = "Backlog";
  }

  // Routing follows live quota, so no provider is known until a session runs.
  const providerTag = latestSession ? providerBadge(latestSession) : "AUTO";

  return {
    task,
    projectName,
    tone,
    statusLabel,
    modelTag: `${providerTag} / ${formatTierBadge(task.complexity)}`,
    latestSession,
  };
}

export function buildProjectLiveSessionTabs(
  projectId: string | null,
  tasks: Task[],
  sessions: SessionRecord[],
  waitingBySession: Record<string, string>,
  exitedBySession: Record<string, boolean>,
): LiveSessionTab[] {
  if (!projectId) {
    return [];
  }

  const candidates = sessions.filter(
    (s): s is SessionRecord & { tmux_session: string } =>
      s.project_id === projectId &&
      s.tmux_session !== null &&
      (s.status === "running" || Boolean(exitedBySession[s.tmux_session])),
  );

  // At most one tab per task: prefer a running session over an older exited one,
  // otherwise keep the newest session for that task.
  const chosenByTask = new Map<string, SessionRecord & { tmux_session: string }>();
  for (const candidate of candidates) {
    const prev = chosenByTask.get(candidate.task_id);
    if (!prev) {
      chosenByTask.set(candidate.task_id, candidate);
      continue;
    }
    const prevRunning = prev.status === "running";
    const nextRunning = candidate.status === "running";
    if (
      (nextRunning && !prevRunning) ||
      (nextRunning === prevRunning &&
        candidate.started_at_unix >= prev.started_at_unix)
    ) {
      chosenByTask.set(candidate.task_id, candidate);
    }
  }

  return Array.from(chosenByTask.values())
    .sort((a, b) =>
      a.started_at_unix !== b.started_at_unix
        ? a.started_at_unix - b.started_at_unix
        : a.id.localeCompare(b.id),
    )
    .map((session) => {
      const taskTitle =
        tasks.find((t) => t.id === session.task_id)?.title ?? session.task_id;
      const providerLabel =
        session.provider_name.split(" (")[0] ?? session.provider_name;
      const isExited =
        Boolean(exitedBySession[session.tmux_session]) ||
        session.status !== "running";
      const waitingReason = isExited
        ? null
        : (waitingBySession[session.tmux_session] ?? null);
      const state: LiveSessionTabState = isExited
        ? "exited"
        : waitingReason
          ? "needs_input"
          : "live";
      return {
        sessionId: session.id,
        tmuxSession: session.tmux_session,
        projectId: session.project_id,
        taskId: session.task_id,
        taskTitle,
        providerLabel,
        model: session.model,
        state,
        waitingReason,
      };
    });
}

export function buildSharedWorkspaceNotice(
  project: Project | null,
  taskId: string | null,
  sessions: SessionRecord[],
): SharedWorkspaceNotice | null {
  if (!project || !taskId) {
    return null;
  }

  const otherRunning = sessions.filter(
    (s) =>
      s.project_id === project.id &&
      s.status === "running" &&
      s.task_id !== taskId,
  );
  if (otherRunning.length === 0) {
    return null;
  }

  const count = otherRunning.length;
  if (project.kind === "git_repository") {
    return {
      activeCount: count,
      projectName: project.name,
      hasOrchestratorRunning: false,
      isolatedWorktree: true,
      message: `${count} other ${count === 1 ? "session is" : "sessions are"} running in ${project.name}. A new session runs in its own isolated git worktree on branch kleiber/${taskId}.`,
    };
  }

  const hasOrchestratorRunning = otherRunning.some(
    (s) => s.mode === "orchestrator",
  );
  const message = hasOrchestratorRunning
    ? `An autonomous Orchestrator session is currently running in ${project.name}. Wait for it to finish before launching another session in this project.`
    : `Shared working tree: ${count} other ${count === 1 ? "agent session is" : "agent sessions are"} running in ${project.name}. Concurrent agents share the same working directory and may overwrite each other's changes.`;

  return {
    activeCount: count,
    projectName: project.name,
    hasOrchestratorRunning,
    isolatedWorktree: false,
    message,
  };
}
