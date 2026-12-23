import type { InputRequest } from "./godMode";
import type { Task } from "./portfolio";
import type { SessionRecord, WorktreeRelease } from "./session";

export type LeadMessageRole = "user" | "lead" | "subagent_event" | "system";

export interface LeadMessage {
  id: string;
  role: LeadMessageRole;
  timestamp_unix: number;
  provider_name: string | null;
  model: string | null;
  text: string;
  spawned_task_ids: string[];
  task_id: string | null;
  session_id: string | null;
}

export interface LeadThread {
  project_id: string;
  thread_path: string;
  active_provider_id: string | null;
  summary: string;
  messages: LeadMessage[];
  raw_markdown: string;
}

export interface LeadMessageRequest {
  project_id: string;
  message: string;
  provider_override?: string | null;
  attachment_paths?: string[];
}

export interface LeadTurnResponse {
  thread: LeadThread;
  provider_id: string;
  provider_name: string;
  model: string;
  failover_notice: string | null;
  spawned_sessions: SessionRecord[];
  spawn_errors: string[];
  /** Subagent replies and task closures the Lead asked for that failed. */
  action_errors: string[];
  worktree_releases: WorktreeRelease[];
}

export interface LeadFailoverResult {
  thread: LeadThread;
  previous_provider_name: string | null;
  provider_id: string;
  provider_name: string;
  model: string;
}

export interface ProjectActivitySummary {
  runningCount: number;
  needsYouCount: number;
  upNextCount: number;
  doneCount: number;
}

/** Summarizes live project counts for the Project Home header and right inspector. */
export function buildProjectActivitySummary(
  projectId: string,
  tasks: Task[],
  sessions: SessionRecord[],
  openInputRequests: InputRequest[],
): ProjectActivitySummary {
  const projectTasks = tasks.filter((t) => t.project_id === projectId);
  const runningTaskIds = new Set(
    sessions
      .filter((s) => s.project_id === projectId && s.status === "running")
      .map((s) => s.task_id),
  );
  const openInputTaskIds = new Set(
    openInputRequests
      .filter((r) => r.project_id === projectId && r.answer === null)
      .map((r) => r.task_id),
  );

  let needsYouCount = 0;
  let upNextCount = 0;
  let doneCount = 0;
  for (const task of projectTasks) {
    if (task.status === "done") {
      doneCount += 1;
    } else if (
      task.status === "awaiting_decision" ||
      openInputTaskIds.has(task.id)
    ) {
      needsYouCount += 1;
    } else if (!runningTaskIds.has(task.id)) {
      upNextCount += 1;
    }
  }
  return {
    runningCount: runningTaskIds.size,
    needsYouCount,
    upNextCount,
    doneCount,
  };
}

export interface UnifiedInboxItem {
  task: Task;
  projectName: string;
  inputRequest: InputRequest | null;
  hasLiveTerminal: boolean;
  category: "decision" | "gate" | "quota";
  summary: string;
}

/** Merges manual blocked tasks and God Mode input requests into one de-duplicated Inbox list. */
export function buildUnifiedInbox(
  tasks: Task[],
  projects: { id: string; name: string }[],
  sessions: SessionRecord[],
  openInputRequests: InputRequest[],
): UnifiedInboxItem[] {
  const byTaskId = new Map<string, InputRequest>();
  for (const req of openInputRequests) {
    if (req.answer === null && !byTaskId.has(req.task_id)) {
      byTaskId.set(req.task_id, req);
    }
  }
  const liveManualTaskIds = new Set(
    sessions
      .filter((s) => s.status === "running" && s.tmux_session !== null)
      .map((s) => s.task_id),
  );

  const items: UnifiedInboxItem[] = [];
  for (const task of tasks) {
    const req = byTaskId.get(task.id) ?? null;
    if (task.status !== "awaiting_decision" && !req) continue;
    if (task.status === "done") continue;

    const projectName =
      projects.find((p) => p.id === task.project_id)?.name ?? task.project_id;
    const raw = req?.question ?? task.blocked_by ?? "Needs your decision.";
    const lower = raw.toLowerCase();
    let category: UnifiedInboxItem["category"] = "decision";
    if (
      req?.kind === "retry_cap_reached" ||
      lower.includes("verification gate failed") ||
      lower.includes(".gate failed")
    ) {
      category = "gate";
    } else if (
      req?.kind === "providers_exhausted" ||
      lower.includes("providers exhausted") ||
      lower.includes("out of quota")
    ) {
      category = "quota";
    }

    items.push({
      task,
      projectName,
      inputRequest: req,
      hasLiveTerminal: liveManualTaskIds.has(task.id),
      category,
      summary: raw,
    });
  }
  return items;
}
