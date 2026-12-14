import { describe, expect, it } from "vitest";
import {
  canResumeSession,
  executionModeLabel,
  extractErrorMessage,
  formatResetCountdown,
  gateVerdictLabel,
  mapKeyboardEventToTmux,
  resumeNotice,
  resolveCustomTerminalKeySequence,
  sessionStatusLabel,
  splitTextWithUrls,
} from "./session";

describe("session domain labels", () => {
  it("formats execution modes, session statuses, gate verdicts, and quota reset countdowns", () => {
    expect(executionModeLabel("conductor")).toBe("Conductor (tmux)");
    expect(executionModeLabel("orchestrator")).toBe(
      "Orchestrator (stream-json)",
    );

    expect(sessionStatusLabel("running")).toBe("Running");
    expect(sessionStatusLabel("completed")).toBe("Completed");
    expect(sessionStatusLabel("failed")).toBe("Failed");
    expect(sessionStatusLabel("rate_limited")).toBe("Rate Limited");

    expect(gateVerdictLabel("passed")).toBe("Gate Green");
    expect(gateVerdictLabel("failed")).toBe("Gate Red");
    expect(gateVerdictLabel("not_configured")).toBe("No Gate");

    expect(formatResetCountdown(0, 1000)).toBe("");
    expect(formatResetCountdown(900, 1000)).toBe("");
    expect(formatResetCountdown(1000 + 30, 1000)).toBe("1m");
    expect(formatResetCountdown(1000 + 45 * 60, 1000)).toBe("45m");
    expect(formatResetCountdown(1000 + 3 * 3600, 1000)).toBe("3h");
    expect(formatResetCountdown(1000 + 4 * 3600 + 15 * 60, 1000)).toBe(
      "4h 15m",
    );
    expect(formatResetCountdown(1000 + 5 * 86_400, 1000)).toBe("5d");
    expect(formatResetCountdown(1000 + 6 * 86_400 + 12 * 3600, 1000)).toBe(
      "6d 12h",
    );

    expect(extractErrorMessage("tmux session exited")).toBe(
      "tmux session exited",
    );
    expect(extractErrorMessage(new Error("boom"))).toBe("boom");
    expect(extractErrorMessage("", "Fallback")).toBe("Fallback");
    expect(extractErrorMessage(null)).toBe("Operation failed");

    expect(mapKeyboardEventToTmux("ArrowDown", false, false, false)).toEqual({
      kind: "special",
      key: "Down",
    });
    expect(mapKeyboardEventToTmux("Tab", false, false, true)).toEqual({
      kind: "special",
      key: "BTab",
    });
    expect(mapKeyboardEventToTmux("Tab", false, false, false)).toEqual({
      kind: "special",
      key: "Tab",
    });
    expect(mapKeyboardEventToTmux("c", true, false, false)).toEqual({
      kind: "special",
      key: "C-c",
    });
    expect(mapKeyboardEventToTmux("d", true, false, false)).toEqual({
      kind: "special",
      key: "C-d",
    });
    expect(mapKeyboardEventToTmux("l", true, false, false)).toEqual({
      kind: "special",
      key: "C-l",
    });
    expect(mapKeyboardEventToTmux("x", true, false, false)).toBeNull();
    expect(mapKeyboardEventToTmux("v", false, true, false)).toBeNull();
    expect(mapKeyboardEventToTmux("Shift", false, false, true)).toBeNull();
    expect(mapKeyboardEventToTmux("a", false, false, false)).toEqual({
      kind: "literal",
      text: "a",
    });

    expect(
      splitTextWithUrls("Open https://claude.ai/oauth?x=1 to login"),
    ).toEqual([
      { text: "Open ", isUrl: false },
      { text: "https://claude.ai/oauth?x=1", isUrl: true },
      { text: " to login", isUrl: false },
    ]);

    expect(
      resolveCustomTerminalKeySequence("keydown", "Enter", true, false, false),
    ).toEqual({ handled: true, sequence: "\x1b\r", copySelection: false });
    expect(
      resolveCustomTerminalKeySequence("keypress", "Enter", true, false, false),
    ).toEqual({ handled: true, sequence: null, copySelection: false });
    expect(
      resolveCustomTerminalKeySequence("keydown", "Enter", false, false, false),
    ).toEqual({ handled: false, sequence: null, copySelection: false });

    // ⌘C copies active xterm selection on keydown and never leaks to the PTY when empty.
    expect(
      resolveCustomTerminalKeySequence(
        "keydown",
        "c",
        false,
        false,
        true,
        false,
        true,
      ),
    ).toEqual({ handled: true, sequence: null, copySelection: true });
    expect(
      resolveCustomTerminalKeySequence(
        "keyup",
        "C",
        false,
        false,
        true,
        false,
        true,
      ),
    ).toEqual({ handled: true, sequence: null, copySelection: false });
    expect(
      resolveCustomTerminalKeySequence(
        "keydown",
        "c",
        false,
        false,
        true,
        false,
        false,
      ),
    ).toEqual({ handled: true, sequence: null, copySelection: false });
    // Ctrl+C and ⌘V remain unhandled by the custom interceptor so SIGINT and paste work.
    expect(
      resolveCustomTerminalKeySequence(
        "keydown",
        "c",
        false,
        true,
        false,
        false,
        true,
      ),
    ).toEqual({ handled: false, sequence: null, copySelection: false });
    expect(
      resolveCustomTerminalKeySequence(
        "keydown",
        "v",
        false,
        false,
        true,
        false,
        false,
      ),
    ).toEqual({ handled: false, sequence: null, copySelection: false });

    const completedSession = {
      id: "s1",
      project_id: "p1",
      task_id: "t1",
      provider_id: "claude-personal",
      provider_name: "Claude Code",
      provider_kind: "claude_cli" as const,
      model: "sonnet",
      effort: "medium" as const,
      mode: "conductor" as const,
      status: "completed" as const,
      allowed_mcps: [],
      estimated_mcp_tokens_saved: 0,
      rtk_enabled: false,
      log_path: "s1.jsonl",
      tmux_session: "kleiber-s1",
      command_preview: "claude",
      started_at_unix: 100,
      finished_at_unix: 200,
      exit_code: 0,
      output_summary: "Ended",
    };
    expect(canResumeSession(completedSession, "in_progress", "conductor")).toBe(
      true,
    );
    expect(
      canResumeSession(
        { ...completedSession, status: "running" },
        "in_progress",
        "conductor",
      ),
    ).toBe(false);
    expect(canResumeSession(completedSession, "done", "conductor")).toBe(false);
    expect(
      canResumeSession(completedSession, "in_progress", "orchestrator"),
    ).toBe(false);
    expect(canResumeSession(null, "in_progress", "conductor")).toBe(false);
  });
});

describe("resumeNotice", () => {
  const session = (provider_id: string, provider_name: string) => ({
    provider_id,
    provider_name,
    model: "sonnet",
  });
  const claude = session("claude-personal", "Claude Code (Claude Pro)");
  const agy = session("antigravity", "Antigravity (Google AI Pro)");

  it("confirms an ordinary resume", () => {
    expect(resumeNotice(claude, claude, [])).toBe(
      "Session resumed on Claude Code (Claude Pro) (sonnet).",
    );
  });

  it("points to Failover when the reopened provider has no quota left", () => {
    const quotas = [{ provider_id: "claude-personal", available_pct: 0 }];
    expect(resumeNotice(claude, claude, quotas)).toBe(
      "Session reopened on Claude Code (Claude Pro), which has no quota left. Use Failover to continue on another provider.",
    );
  });

  it("says when another provider could not continue the conversation", () => {
    expect(resumeNotice(agy, claude, [])).toBe(
      "Started a fresh session on Antigravity (Google AI Pro) (sonnet); it does not continue the Claude Code (Claude Pro) conversation.",
    );
  });
});
