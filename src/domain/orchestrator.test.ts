import { describe, expect, it } from "vitest";
import { proposalKindLabel, proposalStatusLabel } from "./orchestrator";

describe("orchestrator domain labels", () => {
  it("formats proposal kinds and review statuses", () => {
    expect(proposalKindLabel("escalate_tier")).toBe("Escalate Tier");
    expect(proposalKindLabel("downgrade_tier")).toBe("Downgrade Tier");
    expect(proposalKindLabel("update_memory_rule")).toBe("MEMORY.md Rule");

    expect(proposalStatusLabel("pending")).toBe("Pending Review");
    expect(proposalStatusLabel("approved")).toBe("Approved");
    expect(proposalStatusLabel("dismissed")).toBe("Dismissed");
  });
});
