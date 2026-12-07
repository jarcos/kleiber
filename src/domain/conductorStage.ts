import type { TaskComplexity } from "./health";
import type { Project, Task } from "./portfolio";
import type { SessionRecord } from "./session";

export type SidebarScope =
  | { kind: "project"; projectId: string }
  | { kind: "decisions" }
  | { kind: "ready" }
  | { kind: "insights" };

export type TaskListTab = "now" | "done";

export type TaskVisualTone = "blocked" | "running" | "verified" | "ready";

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

export function buildTaskRowPresentation(
  task: Task,
  projects: Project[],
  sessions: SessionRecord[],
): TaskRowPresentation {
  const projectName =
    projects.find((p) => p.id === task.project_id)?.name ?? task.project_id;
  const matchingSessions = sessions
    .filter((s) => s.task_id === task.id)
    .sort((a, b) => b.started_at_unix - a.started_at_unix);
  const latestSession = matchingSessions[0] ?? null;

  let tone: TaskVisualTone = "ready";
  let statusLabel = "Ready · 0 MCP";
  if (task.status === "awaiting_decision") {
    tone = "blocked";
    statusLabel = "Blocked · Decision";
  } else if (task.status === "in_progress" || latestSession?.status === "running") {
    tone = "running";
    statusLabel = latestSession?.tmux_session
      ? "In Progress · tmux"
      : "In Progress";
  } else if (task.status === "done") {
    tone = "verified";
    statusLabel = "Verified · .gate";
  } else if (task.status === "verification") {
    tone = "blocked";
    statusLabel = "Gate · Verification";
  } else if (task.status === "backlog") {
    tone = "ready";
    statusLabel = "Backlog";
  }

  const providerTag = latestSession
    ? latestSession.provider_kind === "claude_cli"
      ? "CLAUDE-CODE"
      : "ANTIGRAVITY"
    : task.complexity === "deep"
      ? "CLAUDE-CODE"
      : "ANTIGRAVITY";

  return {
    task,
    projectName,
    tone,
    statusLabel,
    modelTag: `${providerTag} / ${formatTierBadge(task.complexity)}`,
    latestSession,
  };
}
