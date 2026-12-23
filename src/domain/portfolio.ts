import type { WorktreeRelease } from "./session";
import type { TaskAttachment } from "./attachments";
import type { TaskComplexity } from "./health";

export type ProjectKind = "git_repository" | "non_code_workspace";

export type ProjectPhase =
  | "prioritized"
  | "active"
  | "pilot"
  | "clock"
  | "queue";

export interface Project {
  id: string;
  name: string;
  relative_path: string;
  kind: ProjectKind;
  phase: ProjectPhase;
}

export interface RegisterProjectCommand {
  id: string;
  name: string;
  relative_path: string;
  kind: ProjectKind;
  phase: ProjectPhase;
}

export type KanbanStatus =
  | "backlog"
  | "todo"
  | "in_progress"
  | "awaiting_decision"
  | "verification"
  | "done";

export type TaskPriority = "high" | "medium" | "low";

/** How a task reached Done; null when nothing was recorded (older or imported tasks). */
export type TaskCompletion = "gate_passed" | "no_gate" | "manual";

export interface Task {
  id: string;
  project_id: string;
  external_code: string | null;
  title: string;
  description: string;
  status: KanbanStatus;
  priority: TaskPriority;
  complexity: TaskComplexity;
  verification_command: string | null;
  depends_on: string[];
  blocked_by: string | null;
  /** Images kept for the task; the backend always sends it. */
  attachments?: TaskAttachment[];
  completion?: TaskCompletion | null;
}

export interface MoveTaskOutcome extends Task {
  worktree_releases: WorktreeRelease[];
}

export interface NewTaskInput {
  id: string;
  project_id: string;
  external_code: string | null;
  title: string;
  description: string;
  status: KanbanStatus;
  priority: TaskPriority;
  complexity: TaskComplexity;
  verification_command: string | null;
  depends_on: string[];
  blocked_by: string | null;
}

export interface KanbanFilter {
  project_id: string | null;
  status: KanbanStatus | null;
  priority: TaskPriority | null;
  prioritized_only: boolean;
}

export type ImportFormat = "features_json" | "markdown_kanban";

export interface ImportSummary {
  imported: number;
  skipped_duplicates: number;
}

export interface MemoryDocument {
  project_id: string;
  content: string;
  total_lines: number;
  exceeds_l0_limit: boolean;
}

export interface ColumnDefinition {
  status: KanbanStatus;
  title: string;
}

export const KANBAN_COLUMNS: ColumnDefinition[] = [
  { status: "backlog", title: "Backlog" },
  { status: "todo", title: "To Do" },
  { status: "in_progress", title: "In Progress" },
  { status: "awaiting_decision", title: "Awaiting Decision" },
  { status: "verification", title: "Verification" },
  { status: "done", title: "Done" },
];

export const PROJECT_PHASES: ProjectPhase[] = [
  "prioritized",
  "active",
  "pilot",
  "clock",
  "queue",
];

export function phaseLabel(phase: ProjectPhase): string {
  switch (phase) {
    case "prioritized":
      return "Prioritized";
    case "active":
      return "Active";
    case "pilot":
      return "Pilot";
    case "clock":
      return "Clock";
    case "queue":
      return "Queue";
  }
}

export function projectKindLabel(kind: ProjectKind): string {
  switch (kind) {
    case "git_repository":
      return "Git Repository";
    case "non_code_workspace":
      return "Non-Code Workspace";
  }
}

export function priorityLabel(priority: TaskPriority): string {
  switch (priority) {
    case "high":
      return "High";
    case "medium":
      return "Medium";
    case "low":
      return "Low";
  }
}

export function groupTasksByColumn(
  tasks: Task[],
): Record<KanbanStatus, Task[]> {
  const columns: Record<KanbanStatus, Task[]> = {
    backlog: [],
    todo: [],
    in_progress: [],
    awaiting_decision: [],
    verification: [],
    done: [],
  };
  for (const task of tasks) {
    columns[task.status].push(task);
  }
  return columns;
}

export interface CockpitSummary {
  prioritizedProjects: number;
  totalProjects: number;
  todo: number;
  inProgress: number;
  blocked: number;
  done: number;
}

export function computeCockpitSummary(
  projects: Project[],
  tasks: Task[],
): CockpitSummary {
  let prioritizedProjects = 0;
  for (const project of projects) {
    if (project.phase === "prioritized") prioritizedProjects += 1;
  }

  let todo = 0;
  let inProgress = 0;
  let blocked = 0;
  let done = 0;
  for (const task of tasks) {
    if (task.status === "todo") todo += 1;
    if (task.status === "in_progress") inProgress += 1;
    if (task.status === "awaiting_decision") blocked += 1;
    if (task.status === "done") done += 1;
  }

  return {
    prioritizedProjects,
    totalProjects: projects.length,
    todo,
    inProgress,
    blocked,
    done,
  };
}

/** Describes a finished task, claiming a passing gate only when one was recorded. */
export function describeCompletion(task: Task): {
  label: string;
  gateLabel: string;
  gatePassed: boolean;
} {
  switch (task.completion) {
    case "gate_passed":
      return {
        label: "Verified · .gate",
        gateLabel: ".gate · passed",
        gatePassed: true,
      };
    case "no_gate":
      return {
        label: "Done · No gate",
        gateLabel: ".gate · none",
        gatePassed: false,
      };
    case "manual":
      return {
        label: "Done · Manual",
        gateLabel: ".gate · not run",
        gatePassed: false,
      };
    default:
      return { label: "Done", gateLabel: ".gate · unknown", gatePassed: false };
  }
}
