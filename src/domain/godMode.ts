import type { Project, TaskPriority } from "./portfolio";
import { stripAnsi } from "./sessionLogs";

export type GodModeStatus = "off" | "running" | "paused_for_quota";

export type IdleReason =
  | "at_capacity"
  | "no_eligible_tasks"
  | "eligible_projects_busy"
  | "quota_exhausted";

export type NeedsInputKind =
  | "decision_required"
  | "credential_required"
  | "retry_cap_reached"
  | "providers_exhausted";

export interface InFlightTask {
  task_id: string;
  project_id: string;
  task_title: string;
  provider_id: string;
  provider_name: string;
  model: string;
  started_at_unix: number;
  session_id: string | null;
  cancelled: boolean;
}

export interface GodModeSnapshot {
  status: GodModeStatus;
  enabled: boolean;
  max_concurrent: number;
  in_flight: InFlightTask[];
  idle_reason: IdleReason | null;
}

export interface GodModeCandidate {
  task_id: string;
  project_id: string;
  title: string;
  priority: TaskPriority;
  complexity: string;
  age_rank: number;
}

export interface InputRequest {
  id: string;
  task_id: string;
  project_id: string;
  kind: NeedsInputKind;
  reason: string;
  question: string;
  answer: string | null;
  created_at_unix: number;
  answered_at_unix: number | null;
}

export type ManualSessionActivity =
  | "working"
  | "waiting_for_input"
  | "idle_at_prompt";

export interface ManualSessionRow {
  session_id: string;
  task_id: string;
  task_title: string;
  project_id: string;
  provider_name: string;
  model: string;
  tmux_session: string;
  activity: ManualSessionActivity;
  occupies_slot: boolean;
  summary: string;
  started_at_unix: number;
}

export interface GodModeRunningRow {
  task: InFlightTask;
  log_path: string | null;
  last_activity?: string | null;
}

export interface GodModeOverview {
  snapshot: GodModeSnapshot;
  running: GodModeRunningRow[];
  manual_sessions?: ManualSessionRow[];
  manual_active_count?: number;
  queued: GodModeCandidate[];
  waiting: InputRequest[];
  excluded_project_ids: string[];
}

export interface StopAllReport {
  stopped_tasks: string[];
  terminated_sessions: string[];
}

export type GodModeTone = "off" | "running" | "paused";

export interface GodModeIndicator {
  label: string;
  tone: GodModeTone;
  detail: string;
}

const IDLE_REASONS: Record<IdleReason, string> = {
  at_capacity: "Global session limit reached; waiting for a slot.",
  no_eligible_tasks: "No ready, unblocked tasks in opted-in projects.",
  eligible_projects_busy:
    "Every project with ready tasks already runs a God Mode session.",
  quota_exhausted: "Every provider is out of quota; paused until quota returns.",
};

const NEEDS_INPUT_LABELS: Record<NeedsInputKind, string> = {
  decision_required: "Decision required",
  credential_required: "Credential required",
  retry_cap_reached: "Retry cap reached",
  providers_exhausted: "All providers exhausted",
};

const MANUAL_ACTIVITY_LABELS: Record<ManualSessionActivity, string> = {
  working: "Working",
  waiting_for_input: "Needs input",
  idle_at_prompt: "Idle at prompt",
};

export function describeIdleReason(reason: IdleReason | null): string {
  return reason ? IDLE_REASONS[reason] : "";
}

export function needsInputLabel(kind: NeedsInputKind): string {
  return NEEDS_INPUT_LABELS[kind];
}

export function manualActivityLabel(activity: ManualSessionActivity): string {
  return MANUAL_ACTIVITY_LABELS[activity];
}

export function buildGodModeSlotSummary(
  overview: GodModeOverview | null,
): string | null {
  const active = overview?.manual_active_count ?? 0;
  if (active <= 0) return null;
  return `${active} active manual session${active === 1 ? "" : "s"} currently count${active === 1 ? "s" : ""} toward the concurrency limit.`;
}

export type NeedsInputFilter = "all" | "decision" | "gate" | "quota";

/** Filters open God Mode input requests by category for fast triage. */
export function filterInputRequests(
  requests: InputRequest[],
  filter: NeedsInputFilter,
): InputRequest[] {
  switch (filter) {
    case "all":
      return requests;
    case "decision":
      return requests.filter(
        (r) =>
          r.kind === "decision_required" || r.kind === "credential_required",
      );
    case "gate":
      return requests.filter((r) => r.kind === "retry_cap_reached");
    case "quota":
      return requests.filter((r) => r.kind === "providers_exhausted");
  }
}

/** Formats elapsed runtime for a running God Mode task (`42s`, `4m 12s`, `1h 05m`). */
export function formatElapsed(startedAtUnix: number, nowUnix: number): string {
  const secs = Math.max(0, Math.floor(nowUnix - startedAtUnix));
  if (secs < 60) return `${secs}s`;
  const mins = Math.floor(secs / 60);
  if (mins < 60) {
    const rem = secs % 60;
    return `${mins}m ${String(rem).padStart(2, "0")}s`;
  }
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  return `${hours}h ${String(remMins).padStart(2, "0")}m`;
}

/** Strips ANSI escapes from a waiting question/error and produces a collapsible 3-line preview. */
export function formatWaitingQuestion(raw: string): {
  preview: string;
  full: string;
  truncated: boolean;
} {
  const full = stripAnsi(raw).trim();
  const lines = full.split("\n");
  if (lines.length <= 3 && full.length <= 240) {
    return { preview: full, full, truncated: false };
  }
  const head = lines.slice(0, 3).join("\n");
  const preview =
    head.length > 240 ? `${head.slice(0, 239).trimEnd()}…` : `${head}…`;
  return { preview, full, truncated: true };
}

/** Header and tray summary of the scheduler. */
export function buildGodModeIndicator(
  snapshot: GodModeSnapshot | null,
): GodModeIndicator {
  if (!snapshot || snapshot.status === "off") {
    return {
      label: "God Mode off",
      tone: "off",
      detail: "Autonomous portfolio execution is off.",
    };
  }
  if (snapshot.status === "paused_for_quota") {
    return {
      label: "God Mode paused",
      tone: "paused",
      detail: describeIdleReason("quota_exhausted"),
    };
  }
  return {
    label: `God Mode ${snapshot.in_flight.length}/${snapshot.max_concurrent}`,
    tone: "running",
    detail: describeIdleReason(snapshot.idle_reason) || "Looking for ready tasks.",
  };
}

export interface GodModeProjectRow {
  project: Project;
  excluded: boolean;
  /** Only Git repositories with a passing gate can reach Done without a human. */
  autoCompletes: boolean;
}

export function partitionProjectsForGodMode(
  projects: Project[],
  excludedProjectIds: string[],
): GodModeProjectRow[] {
  const excluded = new Set(excludedProjectIds);
  return projects.map((project) => ({
    project,
    excluded: excluded.has(project.id),
    autoCompletes: project.kind === "git_repository",
  }));
}
