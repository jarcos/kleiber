import type { SessionLogEntry } from "./session";

export interface TokenUsageSummary {
  inputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
}

export type FormattedLogItem =
  | {
      kind: "message";
      text: string;
      timestamp: number;
    }
  | {
      kind: "command";
      label: string;
      output: string;
      exitCode: number | null;
      timestamp: number;
    }
  | {
      kind: "system";
      stream: string;
      text: string;
      timestamp: number;
    };

export interface FormattedSessionLog {
  items: FormattedLogItem[];
  usage: TokenUsageSummary | null;
  hasStructuredEvents: boolean;
  lastHeadline: string | null;
}

/** Strips ANSI CSI/OSC escape sequences and standalone BEL characters for readable UI text. */
export function stripAnsi(raw: string): string {
  // eslint-disable-next-line no-control-regex
  const withoutOsc = raw.replace(/\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)/g, "");
  // eslint-disable-next-line no-control-regex
  const withoutCsi = withoutOsc.replace(/\x1b\[[0-9;?]*[ -/]*[@-~]/g, "");
  // eslint-disable-next-line no-control-regex
  return withoutCsi.replace(/\x1b[@-Z\\-_]|\x07/g, "");
}

function formatCompactCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(n);
}

/** Formats token usage into a compact status pill (e.g. `5.3M in · 98% cached · 16k out`). */
export function formatTokenUsage(usage: TokenUsageSummary | null): string | null {
  if (!usage || (usage.inputTokens === 0 && usage.outputTokens === 0)) {
    return null;
  }
  const parts = [`${formatCompactCount(usage.inputTokens)} in`];
  if (usage.inputTokens > 0 && usage.cachedInputTokens > 0) {
    const pct = Math.min(
      100,
      Math.round((usage.cachedInputTokens / usage.inputTokens) * 100),
    );
    parts.push(`${pct}% cached`);
  }
  if (usage.outputTokens > 0) {
    parts.push(`${formatCompactCount(usage.outputTokens)} out`);
  }
  return parts.join(" · ");
}

function truncateLine(text: string, maxLen = 120): string {
  const single = text.replace(/\s+/g, " ").trim();
  if (single.length <= maxLen) return single;
  return `${single.slice(0, maxLen - 1)}…`;
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function asNumber(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

function asString(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function addUsage(
  current: TokenUsageSummary | null,
  rawUsage: Record<string, unknown>,
): TokenUsageSummary {
  const base = current ?? {
    inputTokens: 0,
    cachedInputTokens: 0,
    outputTokens: 0,
  };
  return {
    inputTokens: base.inputTokens + asNumber(rawUsage.input_tokens),
    cachedInputTokens:
      base.cachedInputTokens +
      asNumber(rawUsage.cached_input_tokens) +
      asNumber(rawUsage.cache_read_input_tokens),
    outputTokens: base.outputTokens + asNumber(rawUsage.output_tokens),
  };
}

/** Parses raw `.jsonl` session entries (Codex JSONL, Claude `stream-json`, or plain text) into readable UI blocks. */
export function parseSessionLogEntries(
  entries: SessionLogEntry[],
): FormattedSessionLog {
  const items: FormattedLogItem[] = [];
  let usage: TokenUsageSummary | null = null;
  let hasStructuredEvents = false;

  for (const entry of entries) {
    const cleaned = stripAnsi(entry.message).trim();
    if (!cleaned) continue;

    if (entry.stream === "agent" && cleaned.startsWith("{")) {
      try {
        const parsed = asRecord(JSON.parse(cleaned));
        if (parsed && typeof parsed.type === "string") {
          hasStructuredEvents = true;
          const eventType = parsed.type;

          if (eventType === "turn.completed") {
            const rawUsage = asRecord(parsed.usage);
            if (rawUsage) usage = addUsage(usage, rawUsage);
            continue;
          }

          if (eventType === "item.completed") {
            const item = asRecord(parsed.item);
            if (!item) continue;
            const itemType = asString(item.type);
            if (itemType === "agent_message" || itemType === "message") {
              const text = asString(item.text)?.trim();
              if (text) {
                items.push({
                  kind: "message",
                  text,
                  timestamp: entry.timestamp_unix,
                });
              }
              continue;
            }
            if (itemType === "command_execution" || itemType === "tool_call") {
              const command =
                asString(item.command) ??
                asString(item.tool) ??
                "command";
              const output =
                asString(item.aggregated_output) ??
                asString(item.output) ??
                "";
              const exitCode =
                typeof item.exit_code === "number" ? item.exit_code : null;
              items.push({
                kind: "command",
                label: truncateLine(command, 96),
                output: stripAnsi(output).trim(),
                exitCode,
                timestamp: entry.timestamp_unix,
              });
              continue;
            }
            continue;
          }

          if (eventType === "assistant") {
            const msg = asRecord(parsed.message);
            const content = Array.isArray(msg?.content) ? msg.content : [];
            for (const block of content) {
              const rec = asRecord(block);
              if (!rec) continue;
              if (rec.type === "text") {
                const text = asString(rec.text)?.trim();
                if (text) {
                  items.push({
                    kind: "message",
                    text,
                    timestamp: entry.timestamp_unix,
                  });
                }
              } else if (rec.type === "tool_use") {
                const name = asString(rec.name) ?? "tool";
                const input = asRecord(rec.input);
                const detail =
                  asString(input?.command) ??
                  asString(input?.file_path) ??
                  "";
                items.push({
                  kind: "command",
                  label: detail ? `${name}: ${truncateLine(detail, 80)}` : name,
                  output: "",
                  exitCode: null,
                  timestamp: entry.timestamp_unix,
                });
              }
            }
            const rawUsage = asRecord(msg?.usage);
            if (rawUsage) usage = addUsage(usage, rawUsage);
            continue;
          }

          if (eventType === "result") {
            const rawUsage = asRecord(parsed.usage);
            if (rawUsage) usage = addUsage(usage, rawUsage);
            const result = asString(parsed.result)?.trim();
            if (result) {
              const last = items[items.length - 1];
              if (!last || last.kind !== "message" || last.text !== result) {
                items.push({
                  kind: "message",
                  text: result,
                  timestamp: entry.timestamp_unix,
                });
              }
            }
            continue;
          }

          // Ignore noisy lifecycle envelopes (`thread.started`, `turn.started`, `item.started`, `system`).
          continue;
        }
      } catch {
        // Fall through to plain line rendering when a line starts with `{` but is not JSON.
      }
    }

    items.push({
      kind: "system",
      stream: entry.stream,
      text: cleaned,
      timestamp: entry.timestamp_unix,
    });
  }

  let lastHeadline: string | null = null;
  for (let i = items.length - 1; i >= 0; i -= 1) {
    const item = items[i]!;
    if (item.kind === "message") {
      lastHeadline = truncateLine(item.text, 120);
      break;
    }
    if (item.kind === "command") {
      lastHeadline = `Ran ${item.label}`;
      break;
    }
  }
  if (!lastHeadline && items.length > 0) {
    const last = items[items.length - 1]!;
    lastHeadline = truncateLine(last.kind === "system" ? last.text : "", 120);
  }

  return { items, usage, hasStructuredEvents, lastHeadline };
}
