import { describe, expect, it } from "vitest";
import {
  executionModeLabel,
  extractErrorMessage,
  formatResetCountdown,
  gateVerdictLabel,
  sessionStatusLabel,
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
  });
});
