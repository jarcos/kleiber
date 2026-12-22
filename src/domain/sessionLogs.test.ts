import { describe, expect, it } from "vitest";
import {
  formatTokenUsage,
  parseSessionLogEntries,
  stripAnsi,
} from "./sessionLogs";

describe("session log formatting", () => {
  it("strips ANSI CSI, OSC, and BEL escape sequences cleanly", () => {
    expect(
      stripAnsi("\x1b[41mERROR\x1b[0m \x1b]0;title\x07build failed\x07"),
    ).toBe("ERROR build failed");
  });

  it("formats Codex JSONL messages, commands, and token usage while hiding noise", () => {
    const parsed = parseSessionLogEntries([
      {
        timestamp_unix: 1,
        stream: "system",
        message: "Launching Codex in Orchestrator mode",
      },
      {
        timestamp_unix: 2,
        stream: "agent",
        message: JSON.stringify({ type: "thread.started", thread_id: "th-1" }),
      },
      {
        timestamp_unix: 3,
        stream: "agent",
        message: JSON.stringify({
          type: "item.completed",
          item: {
            id: "item_1",
            type: "command_execution",
            command: "sh .gate",
            aggregated_output: "\x1b[32m=== GATE GREEN ===\x1b[0m",
            exit_code: 0,
          },
        }),
      },
      {
        timestamp_unix: 4,
        stream: "agent",
        message: JSON.stringify({
          type: "item.completed",
          item: {
            id: "item_2",
            type: "agent_message",
            text: "All tests pass and changes are staged.",
          },
        }),
      },
      {
        timestamp_unix: 5,
        stream: "agent",
        message: JSON.stringify({
          type: "turn.completed",
          usage: {
            input_tokens: 5_316_814,
            cached_input_tokens: 5_228_524,
            output_tokens: 16_428,
          },
        }),
      },
    ]);

    expect(parsed.hasStructuredEvents).toBe(true);
    expect(parsed.items).toEqual([
      {
        kind: "system",
        stream: "system",
        text: "Launching Codex in Orchestrator mode",
        timestamp: 1,
      },
      {
        kind: "command",
        label: "sh .gate",
        output: "=== GATE GREEN ===",
        exitCode: 0,
        timestamp: 3,
      },
      {
        kind: "message",
        text: "All tests pass and changes are staged.",
        timestamp: 4,
      },
    ]);
    expect(formatTokenUsage(parsed.usage)).toBe("5.3M in · 98% cached · 16k out");
    expect(parsed.lastHeadline).toBe("All tests pass and changes are staged.");
  });

  it("formats Claude stream-json assistant text, tool_use, and deduplicates final result", () => {
    const parsed = parseSessionLogEntries([
      {
        timestamp_unix: 10,
        stream: "agent",
        message: JSON.stringify({
          type: "assistant",
          message: {
            content: [
              {
                type: "tool_use",
                name: "Bash",
                input: { command: "cargo test" },
              },
              { type: "text", text: "Fixed the worktree bug." },
            ],
            usage: {
              input_tokens: 2_000,
              cache_read_input_tokens: 1_000,
              output_tokens: 500,
            },
          },
        }),
      },
      {
        timestamp_unix: 11,
        stream: "agent",
        message: JSON.stringify({
          type: "result",
          result: "Fixed the worktree bug.",
        }),
      },
    ]);

    expect(parsed.hasStructuredEvents).toBe(true);
    expect(parsed.items).toHaveLength(2);
    expect(parsed.items[0]).toMatchObject({
      kind: "command",
      label: "Bash: cargo test",
    });
    expect(parsed.items[1]).toMatchObject({
      kind: "message",
      text: "Fixed the worktree bug.",
    });
    expect(formatTokenUsage(parsed.usage)).toBe("2k in · 50% cached · 500 out");
  });

  it("falls back cleanly for non-JSON lines and null/empty usage", () => {
    const parsed = parseSessionLogEntries([
      { timestamp_unix: 1, stream: "agent", message: "  " },
      { timestamp_unix: 2, stream: "agent", message: "{not valid json" },
    ]);
    expect(parsed.hasStructuredEvents).toBe(false);
    expect(parsed.items).toEqual([
      { kind: "system", stream: "agent", text: "{not valid json", timestamp: 2 },
    ]);
    expect(parsed.lastHeadline).toBe("{not valid json");
    expect(formatTokenUsage(null)).toBeNull();
    expect(
      formatTokenUsage({
        inputTokens: 0,
        cachedInputTokens: 0,
        outputTokens: 0,
      }),
    ).toBeNull();
  });
});
