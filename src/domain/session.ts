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
  initial_message?: string | null;
  resume?: boolean;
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
  /** Isolated git worktree the session runs in (null = the project's main working tree). */
  worktree_path?: string | null;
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

export interface WorktreeRelease {
  worktree_path: string;
  branch: string;
  action:
    | { action: "keep"; reason: string }
    | { action: "remove_worktree_and_branch" }
    | { action: "fast_forward_then_remove" };
  merged: boolean;
  removed: boolean;
  branch_kept: boolean;
  summary: string;
}

export function worktreeReleaseNotice(release: WorktreeRelease): string {
  return release.removed
    ? release.summary
    : `${release.summary} Branch ${release.branch} at ${release.worktree_path}.`;
}

export interface VerificationOutcome {
  session_id: string;
  task_id: string;
  evaluation: GateEvaluation;
  task_closed: boolean;
  memory_updated: boolean;
  /** True when the task was handed to a human because no usable verification exists. */
  needs_human_review?: boolean;
  worktree_releases: WorktreeRelease[];
}

export interface FailoverResult {
  handoff_path: string;
  previous_provider: string;
  new_session: SessionRecord;
}

type ResumedSession = Pick<
  SessionRecord,
  "provider_id" | "provider_name" | "model"
>;

/** What to tell the operator after Resume, given the session it continued from. */
export function resumeNotice(
  record: ResumedSession,
  previous: ResumedSession | null,
  quotas: Pick<QuotaState, "provider_id" | "available_pct">[],
): string {
  if (previous && previous.provider_id !== record.provider_id) {
    return `Started a fresh session on ${record.provider_name} (${record.model}); it does not continue the ${previous.provider_name} conversation.`;
  }
  const exhausted = quotas.some(
    (q) => q.provider_id === record.provider_id && q.available_pct === 0,
  );
  return exhausted
    ? `Session reopened on ${record.provider_name}, which has no quota left. Use Failover to continue on another provider.`
    : `Session resumed on ${record.provider_name} (${record.model}).`;
}

export function canResumeSession(
  latestSession: SessionRecord | null,
  taskStatus: string,
  rhythm: ExecutionMode,
): boolean {
  return (
    rhythm === "conductor" &&
    taskStatus !== "done" &&
    latestSession !== null &&
    latestSession.status !== "running"
  );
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

export type TmuxKeyAction =
  | { kind: "special"; key: string }
  | { kind: "literal"; text: string };

const SPECIAL_KEY_MAP: Record<string, string> = {
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Enter: "Enter",
  Escape: "Escape",
  Backspace: "BSpace",
  PageUp: "PageUp",
  PageDown: "PageDown",
  " ": "Space",
};

export function mapKeyboardEventToTmux(
  key: string,
  ctrlKey: boolean,
  metaKey: boolean,
  shiftKey: boolean,
): TmuxKeyAction | null {
  if (metaKey) {
    return null;
  }
  if (ctrlKey) {
    const lower = key.toLowerCase();
    if (lower === "c") return { kind: "special", key: "C-c" };
    if (lower === "d") return { kind: "special", key: "C-d" };
    if (lower === "l") return { kind: "special", key: "C-l" };
    return null;
  }
  if (key === "Tab") {
    return { kind: "special", key: shiftKey ? "BTab" : "Tab" };
  }
  const special = SPECIAL_KEY_MAP[key];
  if (special) {
    return { kind: "special", key: special };
  }
  if (key.length === 1) {
    return { kind: "literal", text: key };
  }
  return null;
}

export interface CustomTerminalKeyDecision {
  handled: boolean;
  sequence: string | null;
  copySelection: boolean;
}

/**
 * Intercepts terminal key combos that xterm.js does not handle natively on macOS:
 * - Shift+Enter emits ESC+CR (`\x1b\r`, universal multiline newline in Claude/agy/Ink TUIs)
 *   while suppressing the subsequent keypress/keyup so the prompt is never submitted.
 * - Cmd+C (`⌘C`) copies an active xterm.js selection (e.g. from Option+drag) on keydown,
 *   and when no selection exists suppresses the key event so nothing is typed into or
 *   interrupts the running agent. Ctrl+C remains untouched so SIGINT (`\x03`) still works.
 */
export function resolveCustomTerminalKeySequence(
  eventType: string,
  key: string,
  shiftKey: boolean,
  ctrlKey: boolean,
  metaKey: boolean,
  altKey = false,
  hasSelection = false,
): CustomTerminalKeyDecision {
  if (key === "Enter" && shiftKey && !ctrlKey && !metaKey && !altKey) {
    return {
      handled: true,
      sequence: eventType === "keydown" ? "\x1b\r" : null,
      copySelection: false,
    };
  }
  if (
    metaKey &&
    !ctrlKey &&
    !altKey &&
    !shiftKey &&
    key.toLowerCase() === "c"
  ) {
    return {
      handled: true,
      sequence: null,
      copySelection: eventType === "keydown" && hasSelection,
    };
  }
  return { handled: false, sequence: null, copySelection: false };
}

export interface TextSegment {
  text: string;
  isUrl: boolean;
}

export function splitTextWithUrls(text: string): TextSegment[] {
  const regex = /(https?:\/\/[^\s<>)"']+)/g;
  const segments: TextSegment[] = [];
  let lastIndex = 0;
  for (const match of text.matchAll(regex)) {
    const idx = match.index ?? 0;
    if (idx > lastIndex) {
      segments.push({ text: text.slice(lastIndex, idx), isUrl: false });
    }
    segments.push({ text: match[0], isUrl: true });
    lastIndex = idx + match[0].length;
  }
  if (lastIndex < text.length) {
    segments.push({ text: text.slice(lastIndex), isUrl: false });
  }
  return segments;
}
