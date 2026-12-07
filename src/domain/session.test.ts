import { describe, expect, it } from "vitest";
import { executionModeLabel, sessionStatusLabel } from "./session";

describe("session domain labels", () => {
  it("formats execution modes and session statuses", () => {
    expect(executionModeLabel("conductor")).toBe("Conductor (tmux)");
    expect(executionModeLabel("orchestrator")).toBe(
      "Orchestrator (stream-json)",
    );

    expect(sessionStatusLabel("running")).toBe("Running");
    expect(sessionStatusLabel("completed")).toBe("Completed");
    expect(sessionStatusLabel("failed")).toBe("Failed");
    expect(sessionStatusLabel("rate_limited")).toBe("Rate Limited");
  });
});
