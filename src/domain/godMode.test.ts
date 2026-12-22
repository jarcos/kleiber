import { describe, expect, it } from "vitest";
import {
  buildGodModeIndicator,
  buildGodModeSlotSummary,
  describeIdleReason,
  manualActivityLabel,
  needsInputLabel,
  partitionProjectsForGodMode,
  type GodModeOverview,
  type GodModeSnapshot,
} from "./godMode";
import type { Project } from "./portfolio";

const snapshot = (over: Partial<GodModeSnapshot> = {}): GodModeSnapshot => ({
  status: "off",
  enabled: false,
  max_concurrent: 2,
  in_flight: [],
  idle_reason: null,
  ...over,
});

describe("God Mode presentation rules", () => {
  it("summarizes the scheduler status for the header and tray", () => {
    expect(buildGodModeIndicator(null)).toEqual({
      label: "God Mode off",
      tone: "off",
      detail: "Autonomous portfolio execution is off.",
    });
    expect(buildGodModeIndicator(snapshot()).tone).toBe("off");

    const running = buildGodModeIndicator(
      snapshot({
        status: "running",
        enabled: true,
        in_flight: [
          {
            task_id: "t1",
            project_id: "p1",
            task_title: "Ship it",
            provider_id: "claude-personal",
            provider_name: "Claude Code",
            model: "opus",
            started_at_unix: 1,
            session_id: null,
            cancelled: false,
          },
        ],
        idle_reason: "at_capacity",
      }),
    );
    expect(running.label).toBe("God Mode 1/2");
    expect(running.tone).toBe("running");
    expect(running.detail).toContain("Global session limit");

    const idle = buildGodModeIndicator(
      snapshot({ status: "running", enabled: true }),
    );
    expect(idle.detail).toBe("Looking for ready tasks.");

    const paused = buildGodModeIndicator(
      snapshot({
        status: "paused_for_quota",
        enabled: true,
        idle_reason: "quota_exhausted",
      }),
    );
    expect(paused.label).toBe("God Mode paused");
    expect(paused.tone).toBe("paused");
  });

  it("labels idle reasons and needs-input kinds in plain English", () => {
    expect(describeIdleReason("no_eligible_tasks")).toContain("No ready");
    expect(describeIdleReason("eligible_projects_busy")).toContain("already");
    expect(describeIdleReason("quota_exhausted")).toContain("quota");
    expect(describeIdleReason("at_capacity")).toContain("limit");
    expect(describeIdleReason(null)).toBe("");

    expect(needsInputLabel("decision_required")).toBe("Decision required");
    expect(needsInputLabel("credential_required")).toBe("Credential required");
    expect(needsInputLabel("retry_cap_reached")).toBe("Retry cap reached");
    expect(needsInputLabel("providers_exhausted")).toBe("All providers exhausted");

    expect(manualActivityLabel("working")).toBe("Working");
    expect(manualActivityLabel("waiting_for_input")).toBe("Needs input");
    expect(manualActivityLabel("idle_at_prompt")).toBe("Idle at prompt");

    expect(buildGodModeSlotSummary(null)).toBeNull();
    const baseOverview: GodModeOverview = {
      snapshot: snapshot({ status: "running", enabled: true }),
      running: [],
      manual_sessions: [],
      manual_active_count: 0,
      queued: [],
      waiting: [],
      excluded_project_ids: [],
    };
    expect(buildGodModeSlotSummary(baseOverview)).toBeNull();
    expect(
      buildGodModeSlotSummary({ ...baseOverview, manual_active_count: 1 }),
    ).toContain("1 active manual session currently counts");
    expect(
      buildGodModeSlotSummary({ ...baseOverview, manual_active_count: 2 }),
    ).toContain("2 active manual sessions currently count");
  });

  it("splits projects into opted-in and excluded lists", () => {
    const projects: Project[] = [
      {
        id: "a",
        name: "Alpha",
        relative_path: "~/a",
        kind: "git_repository",
        phase: "active",
      },
      {
        id: "b",
        name: "Beta",
        relative_path: "~/b",
        kind: "non_code_workspace",
        phase: "queue",
      },
    ];
    const split = partitionProjectsForGodMode(projects, ["b"]);
    expect(split.map((p) => [p.project.id, p.excluded, p.autoCompletes])).toEqual([
      ["a", false, true],
      ["b", true, false],
    ]);
  });
});
