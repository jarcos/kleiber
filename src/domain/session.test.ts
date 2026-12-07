import { describe, expect, it } from "vitest";
import {
  executionModeLabel,
  gateVerdictLabel,
  sessionStatusLabel,
} from "./session";

describe("session domain labels", () => {
  it("formats execution modes, session statuses, and gate verdicts", () => {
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
  });
});
