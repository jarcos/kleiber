import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { InboxView } from "./InboxView";
import type { UnifiedInboxItem } from "../domain/lead";

describe("InboxView", () => {
  const items: UnifiedInboxItem[] = [
    {
      task: {
        id: "t-gate",
        project_id: "p1",
        external_code: null,
        title: "Strava OAuth proxy",
        description: "",
        status: "awaiting_decision",
        priority: "high",
        complexity: "standard",
        verification_command: null,
        depends_on: [],
        blocked_by: "Gate failed",
      },
      projectName: "PaceLoad",
      inputRequest: {
        id: "req-1",
        task_id: "t-gate",
        project_id: "p1",
        kind: "retry_cap_reached",
        reason: "Gate failed",
        question: "\x1b[41mLine 1\x1b[0m\nLine 2\nLine 3\nLine 4",
        answer: null,
        created_at_unix: 1,
        answered_at_unix: null,
      },
      hasLiveTerminal: true,
      category: "gate",
      waitsInTerminal: false,
      summary: "\x1b[41mLine 1\x1b[0m\nLine 2\nLine 3\nLine 4",
    },
    {
      task: {
        id: "t-manual",
        project_id: "p2",
        external_code: null,
        title: "Choose analytics provider",
        description: "",
        status: "awaiting_decision",
        priority: "medium",
        complexity: "light",
        verification_command: null,
        depends_on: [],
        blocked_by: "Plausible or PostHog?",
      },
      projectName: "Kona",
      inputRequest: null,
      hasLiveTerminal: false,
      category: "decision",
      waitsInTerminal: false,
      summary: "Plausible or PostHog?",
    },
    {
      task: {
        id: "t-quota",
        project_id: "p1",
        external_code: null,
        title: "Build Watch HUD",
        description: "",
        status: "in_progress",
        priority: "low",
        complexity: "standard",
        verification_command: null,
        depends_on: [],
        blocked_by: null,
      },
      projectName: "PaceLoad",
      inputRequest: {
        id: "req-q",
        task_id: "t-quota",
        project_id: "p1",
        kind: "providers_exhausted",
        reason: "No quota",
        question: "All providers exhausted",
        answer: null,
        created_at_unix: 2,
        answered_at_unix: null,
      },
      hasLiveTerminal: false,
      category: "quota",
      waitsInTerminal: false,
      summary: "All providers exhausted",
    },
  ];

  it("filters unified inbox items, expands errors, replies to live subagents, unblocks manual items, and requeues exhausted tasks", async () => {
    const onAnswerInput = vi.fn().mockResolvedValue(undefined);
    const onUnblockTask = vi.fn().mockResolvedValue(undefined);
    const onMarkDone = vi.fn().mockResolvedValue(undefined);
    const onRequeueExhausted = vi.fn().mockResolvedValue(undefined);
    const onOpenInProject = vi.fn();
    const user = userEvent.setup();

    render(
      <InboxView
        items={items}
        onAnswerInput={onAnswerInput}
        onUnblockTask={onUnblockTask}
        onMarkDone={onMarkDone}
        onRequeueExhausted={onRequeueExhausted}
        onOpenInProject={onOpenInProject}
      />,
    );

    expect(screen.getByText("Strava OAuth proxy")).toBeInTheDocument();
    expect(screen.queryByText("Line 4")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Expand details" }));
    expect(screen.getByText(/Line 4/)).toBeInTheDocument();

    await user.type(
      screen.getByRole("textbox", { name: "Inbox reply for t-gate" }),
      "Run npm ci and retry",
    );
    await user.click(screen.getByRole("button", { name: "Reply & Send" }));
    expect(onAnswerInput).toHaveBeenCalledWith("req-1", "Run npm ci and retry");

    await user.click(screen.getByRole("button", { name: "Unblock & Ready" }));
    expect(onUnblockTask).toHaveBeenCalledWith("t-manual");

    await user.click(
      screen.getByRole("button", { name: "Re-queue all exhausted (1)" }),
    );
    expect(onRequeueExhausted).toHaveBeenCalled();

    await user.click(
      screen.getAllByRole("button", { name: "Open in PaceLoad ↗" })[0]!,
    );
    expect(onOpenInProject).toHaveBeenCalledWith("p1", "t-gate");

    await user.click(screen.getByRole("button", { name: "Decisions" }));
    expect(screen.queryByText("Strava OAuth proxy")).not.toBeInTheDocument();
    expect(screen.getByText("Choose analytics provider")).toBeInTheDocument();
  });

  it("shows empty state when inbox is clear", () => {
    render(
      <InboxView
        items={[]}
        onAnswerInput={vi.fn()}
        onUnblockTask={vi.fn()}
        onMarkDone={vi.fn()}
        onRequeueExhausted={vi.fn()}
        onOpenInProject={vi.fn()}
      />,
    );
    expect(screen.getByText("Inbox clear")).toBeInTheDocument();
  });
});
