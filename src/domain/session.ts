import type {
  ModelEffort,
  ModelRecommendation,
  ProviderKind,
} from "./health";

export type ExecutionMode = "conductor" | "orchestrator";

export type SessionStatus =
  | "running"
  | "completed"
  | "failed"
  | "rate_limited";

export interface McpSelection {
  selected_servers: string[];
  omitted_servers: string[];
  estimated_tokens_saved: number;
}

export interface ContextPack {
  prompt_markdown: string;
  estimated_tokens: number;
  l0_memory_lines: number;
  warnings: string[];
}

export interface LaunchTaskInput {
  task_id: string;
  mode: ExecutionMode;
  required_capabilities: string[];
  provider_override: string | null;
}

export interface LaunchPlan {
  project_id: string;
  project_name: string;
  working_dir: string;
  task_id: string;
  task_title: string;
  mode: ExecutionMode;
  recommendation: ModelRecommendation;
  mcp_selection: McpSelection;
  context_pack: ContextPack;
  rtk_enabled: boolean;
  command_preview: string;
}

export interface SessionRecord {
  id: string;
  project_id: string;
  task_id: string;
  provider_id: string;
  provider_name: string;
  provider_kind: ProviderKind;
  model: string;
  effort: ModelEffort;
  mode: ExecutionMode;
  status: SessionStatus;
  allowed_mcps: string[];
  estimated_mcp_tokens_saved: number;
  rtk_enabled: boolean;
  log_path: string;
  tmux_session: string | null;
  command_preview: string;
  started_at_unix: number;
  finished_at_unix: number | null;
  exit_code: number | null;
  output_summary: string;
}

export interface SessionLogEntry {
  timestamp_unix: number;
  stream: string;
  message: string;
}

export interface QuotaState {
  provider_id: string;
  available_pct: number;
  window_5h_pct: number;
  window_5h_reset_unix: number;
  weekly_pct: number;
  weekly_reset_unix: number;
  sessions_launched: number;
  rate_limit_hits: number;
  last_updated_unix: number;
}

export type GateVerdict = "passed" | "failed" | "not_configured";

export interface GateEvaluation {
  verdict: GateVerdict;
  command: string | null;
  exit_code: number | null;
  tail_output: string;
}

export interface VerificationOutcome {
  session_id: string;
  task_id: string;
  evaluation: GateEvaluation;
  task_closed: boolean;
  memory_updated: boolean;
}

export interface FailoverResult {
  handoff_path: string;
  previous_provider: string;
  new_session: SessionRecord;
}

export function executionModeLabel(mode: ExecutionMode): string {
  switch (mode) {
    case "conductor":
      return "Conductor (tmux)";
    case "orchestrator":
      return "Orchestrator (stream-json)";
  }
}

export function sessionStatusLabel(status: SessionStatus): string {
  switch (status) {
    case "running":
      return "Running";
    case "completed":
      return "Completed";
    case "failed":
      return "Failed";
    case "rate_limited":
      return "Rate Limited";
  }
}

export function gateVerdictLabel(verdict: GateVerdict): string {
  switch (verdict) {
    case "passed":
      return "Gate Green";
    case "failed":
      return "Gate Red";
    case "not_configured":
      return "No Gate";
  }
}

export function formatResetCountdown(
  resetUnix: number,
  nowUnix: number,
): string {
  if (resetUnix <= 0 || resetUnix <= nowUnix) {
    return "";
  }
  const diff = resetUnix - nowUnix;
  if (diff >= 86_400) {
    const days = Math.floor(diff / 86_400);
    const hours = Math.floor((diff % 86_400) / 3_600);
    return hours > 0 ? `${days}d ${hours}h` : `${days}d`;
  }
  if (diff >= 3_600) {
    const hours = Math.floor(diff / 3_600);
    const mins = Math.floor((diff % 3_600) / 60);
    return mins > 0 ? `${hours}h ${mins}m` : `${hours}h`;
  }
  return `${Math.max(1, Math.ceil(diff / 60))}m`;
}

export function extractErrorMessage(
  err: unknown,
  fallback = "Operation failed",
): string {
  if (typeof err === "string" && err.trim().length > 0) {
    return err;
  }
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  return fallback;
}
