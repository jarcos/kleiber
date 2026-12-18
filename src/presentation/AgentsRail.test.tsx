import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { TaskRowPresentation } from "../domain/conductorStage";
import type { Task } from "../domain/portfolio";
import { AgentsRail } from "./AgentsRail";

function row(
  id: string,
  title: string,
  tone: TaskRowPresentation["tone"],
  statusLabel: string,
): TaskRowPresentation {
  return {
    task: { id, title } as Task,
    projectName: "p",
    tone,
    statusLabel,
    modelTag: "sonnet",
    latestSession: null,
  };
}

describe("AgentsRail", () => {
  const rows = [
    row("t1", "build rail", "running", "Running"),
    row("t2", "Fix bug", "blocked", "Needs input"),
  ];

  it("shows one avatar per agent with name and status in the tooltip", () => {
    render(
      <AgentsRail
        rows={rows}
        activeTaskId="t2"
        onSelectTask={vi.fn()}
        onExpand={vi.fn()}
        onOpenNewTask={vi.fn()}
      />,
    );
    const first = screen.getByRole("button", {
      name: "build rail — Running",
    });
    expect(first).toHaveTextContent("B");
    expect(first).toHaveAttribute("title", "build rail — Running");
    expect(first).not.toHaveAttribute("aria-current");
    expect(
      screen.getByRole("button", { name: "Fix bug — Needs input" }),
    ).toHaveAttribute("aria-current", "true");
    const dots = screen.getAllByTestId("agent-status-dot");
    expect(dots[0]?.className).toContain("--blue");
    expect(dots[1]?.className).toContain("--amber");
  });

  it("opens an agent and exposes expand and new task", async () => {
    const user = userEvent.setup();
    const onSelectTask = vi.fn();
    const onExpand = vi.fn();
    const onOpenNewTask = vi.fn();
    render(
      <AgentsRail
        rows={rows}
        activeTaskId={null}
        onSelectTask={onSelectTask}
        onExpand={onExpand}
        onOpenNewTask={onOpenNewTask}
      />,
    );
    await user.click(
      screen.getByRole("button", { name: "Fix bug — Needs input" }),
    );
    expect(onSelectTask).toHaveBeenCalledWith("t2");
    await user.click(
      screen.getByRole("button", { name: "Expand agents column" }),
    );
    await user.click(screen.getByRole("button", { name: "New Task" }));
    expect(onExpand).toHaveBeenCalled();
    expect(onOpenNewTask).toHaveBeenCalled();
  });
});
