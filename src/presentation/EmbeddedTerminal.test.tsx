import { act, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FileDropEvent } from "../domain/terminalDrop";
import { EmbeddedTerminal } from "./EmbeddedTerminal";

function setup() {
  let emitDrop: (event: FileDropEvent) => void = () => {};
  let emitExit: (session: string) => void = () => {};
  const stopDrop = vi.fn();
  const onWrite = vi.fn().mockResolvedValue(undefined);
  const onAttach = vi.fn().mockResolvedValue(undefined);
  const onSubscribeFileDrop = vi.fn(
    async (handler: (event: FileDropEvent) => void) => {
      emitDrop = handler;
      return stopDrop;
    },
  );
  const view = render(
    <EmbeddedTerminal
      tmuxSession="kleiber-s1"
      effectiveTheme="dark"
      onAttach={onAttach}
      onWrite={onWrite}
      onResize={vi.fn().mockResolvedValue(undefined)}
      onDetach={vi.fn().mockResolvedValue(undefined)}
      onOpenUrl={vi.fn().mockResolvedValue(undefined)}
      onSubscribeData={async () => () => {}}
      onSubscribeExit={async (handler) => {
        emitExit = handler;
        return () => {};
      }}
      onSubscribeFileDrop={onSubscribeFileDrop}
    />,
  );
  const terminal = screen.getByTestId("embedded-pty-terminal");
  return {
    ...view,
    terminal,
    onWrite,
    stopDrop,
    emit: (event: FileDropEvent) => act(() => emitDrop(event)),
    exit: () => act(() => emitExit("kleiber-s1")),
    // Ready once attached AND the drop listener registered (a later effect).
    live: () => waitFor(() => expect(onSubscribeFileDrop).toHaveBeenCalled()),
  };
}

describe("EmbeddedTerminal file drag-and-drop", () => {
  let underCursor: Element | null = null;

  beforeEach(() => {
    underCursor = null;
    document.elementFromPoint = vi.fn(() => underCursor);
  });

  afterEach(() => {
    Reflect.deleteProperty(document, "elementFromPoint");
  });

  const overlay = () => screen.queryByTestId("terminal-drop-overlay");

  it("inserts a single dropped file path escaped at the cursor", async () => {
    const t = setup();
    await t.live();
    underCursor = t.terminal;

    t.emit({ type: "drop", paths: ["/tmp/My Shot.png"], x: 10, y: 20 });

    expect(document.elementFromPoint).toHaveBeenCalledWith(10, 20);
    expect(t.onWrite).toHaveBeenCalledWith(
      "kleiber-s1",
      "/tmp/My\\ Shot.png ",
    );
  });

  it("inserts several dropped files space-separated in one write", async () => {
    const t = setup();
    await t.live();
    underCursor = t.terminal.firstElementChild;

    t.emit({
      type: "drop",
      paths: ["/tmp/a.png", "/tmp/b c.jpg", "/tmp/d.pdf"],
      x: 1,
      y: 1,
    });

    expect(t.onWrite).toHaveBeenCalledTimes(1);
    expect(t.onWrite).toHaveBeenCalledWith(
      "kleiber-s1",
      "/tmp/a.png /tmp/b\\ c.jpg /tmp/d.pdf ",
    );
  });

  it("shows drop-target feedback only while files hover this terminal", async () => {
    const t = setup();
    await t.live();
    expect(overlay()).not.toBeInTheDocument();

    underCursor = t.terminal;
    t.emit({ type: "over", x: 1, y: 1 });
    expect(overlay()).toBeInTheDocument();

    underCursor = document.body;
    t.emit({ type: "over", x: 900, y: 900 });
    expect(overlay()).not.toBeInTheDocument();

    underCursor = t.terminal;
    t.emit({ type: "over", x: 1, y: 1 });
    t.emit({ type: "leave" });
    expect(overlay()).not.toBeInTheDocument();

    t.emit({ type: "over", x: 1, y: 1 });
    t.emit({ type: "drop", paths: ["/tmp/a"], x: 1, y: 1 });
    expect(overlay()).not.toBeInTheDocument();
  });

  it("ignores drops outside the terminal or without file paths", async () => {
    const t = setup();
    await t.live();

    underCursor = document.body;
    t.emit({ type: "drop", paths: ["/tmp/a"], x: 1, y: 1 });
    underCursor = null;
    t.emit({ type: "drop", paths: ["/tmp/a"], x: 1, y: 1 });
    underCursor = t.terminal;
    t.emit({ type: "drop", paths: [], x: 1, y: 1 });

    expect(t.onWrite).not.toHaveBeenCalled();
  });

  it("rejects drops once the session has exited", async () => {
    const t = setup();
    await t.live();
    underCursor = t.terminal;
    t.emit({ type: "over", x: 1, y: 1 });
    t.exit();
    expect(overlay()).not.toBeInTheDocument();

    t.emit({ type: "over", x: 1, y: 1 });
    t.emit({ type: "drop", paths: ["/tmp/a"], x: 1, y: 1 });

    expect(overlay()).not.toBeInTheDocument();
    expect(t.onWrite).not.toHaveBeenCalled();
  });

  it("unsubscribes from file drops on unmount", async () => {
    const t = setup();
    await t.live();
    t.unmount();
    expect(t.stopDrop).toHaveBeenCalled();
  });

  it("detaches previous session and routes file drops strictly to the newly active session when switching", async () => {
    let emitDrop: (event: FileDropEvent) => void = () => {};
    const onWrite = vi.fn().mockResolvedValue(undefined);
    const onAttach = vi.fn().mockResolvedValue(undefined);
    const onDetach = vi.fn().mockResolvedValue(undefined);
    const onSubscribeFileDrop = vi.fn(
      async (handler: (event: FileDropEvent) => void) => {
        emitDrop = handler;
        return () => {};
      },
    );

    const commonProps = {
      effectiveTheme: "dark" as const,
      onAttach,
      onWrite,
      onResize: vi.fn().mockResolvedValue(undefined),
      onDetach,
      onOpenUrl: vi.fn().mockResolvedValue(undefined),
      onSubscribeData: async () => () => {},
      onSubscribeExit: async () => () => {},
      onSubscribeFileDrop,
    };

    const view = render(
      <EmbeddedTerminal key="kleiber-s1" tmuxSession="kleiber-s1" {...commonProps} />,
    );
    await waitFor(() => expect(onSubscribeFileDrop).toHaveBeenCalledTimes(1));

    // Switch to second session (remounting via key as ConductorStage does on tab switch).
    view.rerender(
      <EmbeddedTerminal key="kleiber-s2" tmuxSession="kleiber-s2" {...commonProps} />,
    );
    await waitFor(() => expect(onDetach).toHaveBeenCalledWith("kleiber-s1"));
    await waitFor(() => expect(onSubscribeFileDrop).toHaveBeenCalledTimes(2));

    underCursor = screen.getByTestId("embedded-pty-terminal");
    act(() => emitDrop({ type: "drop", paths: ["/tmp/spec.md"], x: 5, y: 5 }));

    expect(onWrite).toHaveBeenCalledTimes(1);
    expect(onWrite).toHaveBeenCalledWith("kleiber-s2", "/tmp/spec.md ");
  });
});
