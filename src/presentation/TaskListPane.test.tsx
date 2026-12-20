import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { TaskRowPresentation } from "../domain/conductorStage";
import type { Task } from "../domain/portfolio";
import { TaskListPane } from "./TaskListPane";

function row(
  id: string,
  status: Task["status"] = "todo",
  project = "p1",
): TaskRowPresentation {
  return {
    task: {
      id,
      project_id: project,
      external_code: null,
      title: `Task ${id}`,
      description: "",
      status,
      priority: "medium",
      complexity: "light",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
      attachments: [],
    },
    projectName: project,
    tone: "ready",
    statusLabel: "Ready",
    modelTag: "CLAUDE / LIGHT",
    latestSession: null,
  };
}

function setup(rows: TaskRowPresentation[]) {
  const props = {
    scopeTitle: "Demo",
    showWorkspaceTools: false,
    rhythm: "conductor" as const,
    tab: "now" as const,
    nowRows: rows,
    doneRows: [],
    activeTaskId: null,
    collapsed: false,
    onToggleCollapsed: vi.fn(),
    onChangeRhythm: vi.fn(),
    onChangeTab: vi.fn(),
    onSelectTask: vi.fn(),
    onReorderTask: vi.fn(),
    onOpenNewTask: vi.fn(),
    onOpenWorkspaceDrawer: vi.fn(),
  };
  render(<TaskListPane {...props} />);
  const buttons = rows.map((r) =>
    screen.getByRole("button", { name: new RegExp(r.task.title) }),
  );
  // jsdom has no layout: every row is 40px tall, stacked from the top.
  buttons.forEach((button, index) => {
    button.getBoundingClientRect = () =>
      ({
        top: index * 40,
        bottom: index * 40 + 40,
        height: 40,
        left: 0,
        right: 200,
        width: 200,
        x: 0,
        y: index * 40,
        toJSON: () => ({}),
      }) as DOMRect;
  });
  return { props, buttons };
}

describe("TaskListPane reordering", () => {
  it("drags a task to a new place and shows a drop indicator while dragging", () => {
    const { props, buttons } = setup([row("a"), row("b"), row("c")]);

    fireEvent.mouseDown(buttons[0]!, { button: 0, clientX: 10, clientY: 20 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 100 });

    expect(buttons[2]).toHaveAttribute("data-drop", "after");
    expect(buttons[0]).toHaveAttribute("data-dragging", "true");

    fireEvent.mouseUp(window, { clientX: 10, clientY: 100 });

    expect(props.onReorderTask).toHaveBeenCalledWith("a", 2);
    expect(buttons[2]).not.toHaveAttribute("data-drop");
  });

  it("drops above a row when dragging upwards", () => {
    const { props, buttons } = setup([row("a"), row("b"), row("c")]);

    fireEvent.mouseDown(buttons[2]!, { button: 0, clientX: 10, clientY: 100 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 5 });
    expect(buttons[0]).toHaveAttribute("data-drop", "before");
    fireEvent.mouseUp(window);

    expect(props.onReorderTask).toHaveBeenCalledWith("c", 0);
  });

  it("only offers drop targets inside the task's own status group", () => {
    const { props, buttons } = setup([
      row("a", "todo"),
      row("b", "todo"),
      row("z", "backlog"),
    ]);

    fireEvent.mouseDown(buttons[0]!, { button: 0, clientX: 10, clientY: 20 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 110 });
    expect(buttons[2]).not.toHaveAttribute("data-drop");
    expect(buttons[1]).toHaveAttribute("data-drop", "after");
    fireEvent.mouseUp(window);

    expect(props.onReorderTask).toHaveBeenCalledWith("a", 1);
  });

  it("a plain click still selects and never reorders", () => {
    const { props, buttons } = setup([row("a"), row("b")]);

    fireEvent.mouseDown(buttons[0]!, { button: 0, clientX: 10, clientY: 20 });
    fireEvent.mouseMove(window, { clientX: 12, clientY: 22 });
    fireEvent.mouseUp(window);
    fireEvent.click(buttons[0]!);

    expect(props.onReorderTask).not.toHaveBeenCalled();
    expect(props.onSelectTask).toHaveBeenCalledWith("a");
  });

  it("does not select the task after a drag ends over it", () => {
    const { props, buttons } = setup([row("a"), row("b")]);

    fireEvent.mouseDown(buttons[0]!, { button: 0, clientX: 10, clientY: 20 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 70 });
    fireEvent.mouseUp(window);
    fireEvent.click(buttons[0]!);

    expect(props.onSelectTask).not.toHaveBeenCalled();
  });

  it("ignores dropping on its own place and non-primary buttons", () => {
    const { props, buttons } = setup([row("a"), row("b")]);

    fireEvent.mouseDown(buttons[0]!, { button: 0, clientX: 10, clientY: 20 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 25 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 3 });
    fireEvent.mouseUp(window);
    fireEvent.mouseDown(buttons[0]!, { button: 2, clientX: 10, clientY: 20 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 70 });
    fireEvent.mouseUp(window);

    expect(props.onReorderTask).not.toHaveBeenCalled();
  });

  it("cancels a drag with Escape", () => {
    const { props, buttons } = setup([row("a"), row("b")]);

    fireEvent.mouseDown(buttons[0]!, { button: 0, clientX: 10, clientY: 20 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 70 });
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.mouseUp(window);

    expect(buttons[0]).not.toHaveAttribute("data-dragging");
    expect(props.onReorderTask).not.toHaveBeenCalled();
  });

  it("moves the focused task with Alt+ArrowDown and Alt+ArrowUp and announces it", () => {
    const { props, buttons } = setup([row("a"), row("b"), row("c")]);

    buttons[1]!.focus();
    fireEvent.keyDown(buttons[1]!, { key: "ArrowDown", altKey: true });
    expect(props.onReorderTask).toHaveBeenLastCalledWith("b", 2);
    expect(screen.getByTestId("task-order-announcement")).toHaveTextContent(
      "Moved Task b to position 3 of 3.",
    );

    fireEvent.keyDown(buttons[1]!, { key: "ArrowUp", altKey: true });
    expect(props.onReorderTask).toHaveBeenLastCalledWith("b", 0);
    expect(screen.getByTestId("task-order-announcement")).toHaveTextContent(
      "Moved Task b to position 1 of 3.",
    );
  });

  it("announces instead of moving when already first or last", () => {
    const { props, buttons } = setup([row("a"), row("b")]);

    fireEvent.keyDown(buttons[0]!, { key: "ArrowUp", altKey: true });
    expect(screen.getByTestId("task-order-announcement")).toHaveTextContent("Task a is already first.");
    fireEvent.keyDown(buttons[1]!, { key: "ArrowDown", altKey: true });
    expect(screen.getByTestId("task-order-announcement")).toHaveTextContent("Task b is already last.");

    expect(props.onReorderTask).not.toHaveBeenCalled();
  });

  it("leaves plain arrows and other Alt chords alone", () => {
    const { props, buttons } = setup([row("a"), row("b")]);

    fireEvent.keyDown(buttons[0]!, { key: "ArrowDown" });
    fireEvent.keyDown(buttons[0]!, { key: "x", altKey: true });
    fireEvent.keyDown(buttons[0]!, { key: "ArrowDown", altKey: true, metaKey: true });

    expect(props.onReorderTask).not.toHaveBeenCalled();
  });

  it("moves only inside the status group with the keyboard", () => {
    const { props, buttons } = setup([row("a", "todo"), row("z", "backlog")]);

    fireEvent.keyDown(buttons[0]!, { key: "ArrowDown", altKey: true });

    expect(props.onReorderTask).not.toHaveBeenCalled();
    expect(screen.getByTestId("task-order-announcement")).toHaveTextContent("Task a is already last.");
  });

  it("documents the keyboard alternative for assistive technology", () => {
    const { buttons } = setup([row("a"), row("b")]);

    expect(buttons[0]).toHaveAttribute(
      "aria-keyshortcuts",
      "Alt+ArrowUp Alt+ArrowDown",
    );
    expect(screen.getByText(/Alt plus Up or Down arrow/)).toBeInTheDocument();
  });
});
