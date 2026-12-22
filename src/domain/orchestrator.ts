import type { TaskComplexity } from "./health";
import type { GateVerdict, SessionStatus, WorktreeRelease } from "./session";

export interface BatchRunRequest {
  project_id: string | null;
  max_tasks: number;
}

export interface BatchTaskOutcome {
  task_id: string;
  task_title: string;
  session_id: string;
  session_status: SessionStatus;
  /** null when the last session did not complete, so nothing was verified. */
  verdict: GateVerdict | null;
  task_closed: boolean;
  attempts: number;
  blocked_reason: string | null;
  worktree_release: WorktreeRelease | null;
}

export interface BatchRunReport {
  attempted: number;
  closed: number;
  blocked: number;
  outcomes: BatchTaskOutcome[];
  notified: boolean;
  /** Why the batch ended before reaching every selected task. */
  stopped_reason: string | null;
}

export interface ModelPerformanceSummary {
  provider_id: string;
  provider_name: string;
  model: string;
  complexity: TaskComplexity;
  total_runs: number;
  passed_runs: number;
  pass_rate_pct: number;
  total_mcp_tokens_saved: number;
  avg_duration_secs: number;
}

export type ProposalKind =
  | "escalate_tier"
  | "downgrade_tier"
  | "update_memory_rule";

export type ProposalStatus = "pending" | "approved" | "dismissed";

export interface ImprovementProposal {
  id: string;
  project_id: string;
  kind: ProposalKind;
  title: string;
  rationale: string;
  suggested_change: string;
  status: ProposalStatus;
  created_at_unix: number;
}

export interface TelemetryOverview {
  total_runs: number;
  pass_rate_pct: number;
  total_mcp_tokens_saved: number;
  by_model: ModelPerformanceSummary[];
  proposals: ImprovementProposal[];
}

export interface SkillSyncReport {
  project_id: string;
  skills_synced: number;
  files_written: string[];
}

export function proposalKindLabel(kind: ProposalKind): string {
  switch (kind) {
    case "escalate_tier":
      return "Escalate Tier";
    case "downgrade_tier":
      return "Downgrade Tier";
    case "update_memory_rule":
      return "MEMORY.md Rule";
  }
}

export function proposalStatusLabel(status: ProposalStatus): string {
  switch (status) {
    case "pending":
      return "Pending Review";
    case "approved":
      return "Approved";
    case "dismissed":
      return "Dismissed";
  }
}
