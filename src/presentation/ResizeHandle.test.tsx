import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ResizeHandle } from "./ResizeHandle";

function setup(overrides: Partial<Parameters<typeof ResizeHandle>[0]> = {}) {
  const props = {
    label: "Resize projects sidebar",
    value: 248,
    min: 180,
    max: 420,
    onResize: vi.fn(),
    onCommit: vi.fn(),
    onReset: vi.fn(),
    ...overrides,
  };
  render(<ResizeHandle {...props} />);
  return { props, handle: screen.getByRole("separator") };
}

describe("ResizeHandle", () => {
  it("is a focusable vertical separator with ARIA values", () => {
    const { handle } = setup();
    expect(handle).toHaveAttribute("aria-label", "Resize projects sidebar");
    expect(handle).toHaveAttribute("aria-orientation", "vertical");
    expect(handle).toHaveAttribute("aria-valuenow", "248");
    expect(handle).toHaveAttribute("aria-valuemin", "180");
    expect(handle).toHaveAttribute("aria-valuemax", "420");
    expect(handle).toHaveAttribute("tabindex", "0");
  });

  it("resizes while dragging and commits once on release", () => {
    const { handle, props } = setup();
    fireEvent.mouseDown(handle, { clientX: 100, button: 0 });
    fireEvent.mouseMove(window, { clientX: 140 });
    expect(props.onResize).toHaveBeenLastCalledWith(288);
    fireEvent.mouseMove(window, { clientX: 60 });
    expect(props.onResize).toHaveBeenLastCalledWith(208);
    expect(props.onCommit).not.toHaveBeenCalled();
    fireEvent.mouseUp(window);
    expect(props.onCommit).toHaveBeenCalledTimes(1);

    fireEvent.mouseMove(window, { clientX: 500 });
    expect(props.onResize).toHaveBeenCalledTimes(2);
  });

  it("ignores non-primary buttons", () => {
    const { handle, props } = setup();
    fireEvent.mouseDown(handle, { clientX: 100, button: 2 });
    fireEvent.mouseMove(window, { clientX: 140 });
    expect(props.onResize).not.toHaveBeenCalled();
  });

  it("restores the default on double click", () => {
    const { handle, props } = setup();
    fireEvent.doubleClick(handle);
    expect(props.onReset).toHaveBeenCalledTimes(1);
  });

  it("resizes with arrow keys, large steps and Home/End, committing each time", () => {
    const { handle, props } = setup();
    fireEvent.keyDown(handle, { key: "ArrowRight" });
    expect(props.onResize).toHaveBeenLastCalledWith(264);
    fireEvent.keyDown(handle, { key: "ArrowLeft" });
    expect(props.onResize).toHaveBeenLastCalledWith(232);
    fireEvent.keyDown(handle, { key: "ArrowRight", shiftKey: true });
    expect(props.onResize).toHaveBeenLastCalledWith(312);
    fireEvent.keyDown(handle, { key: "Home" });
    expect(props.onResize).toHaveBeenLastCalledWith(180);
    fireEvent.keyDown(handle, { key: "End" });
    expect(props.onResize).toHaveBeenLastCalledWith(420);
    expect(props.onCommit).toHaveBeenCalledTimes(5);
    fireEvent.keyDown(handle, { key: "a" });
    expect(props.onResize).toHaveBeenCalledTimes(5);
  });

  it("inverts the drag direction for a handle on a panel's left edge", () => {
    const { handle, props } = setup({ edge: "start" });
    fireEvent.mouseDown(handle, { clientX: 100, button: 0 });
    fireEvent.mouseMove(window, { clientX: 140 });
    expect(props.onResize).toHaveBeenLastCalledWith(208);
    fireEvent.mouseUp(window);
    fireEvent.keyDown(handle, { key: "ArrowLeft" });
    expect(props.onResize).toHaveBeenLastCalledWith(264);
  });
});
