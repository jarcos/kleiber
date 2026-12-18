import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FileDropEvent } from "../domain/terminalDrop";
import { EmbeddedTerminal } from "./EmbeddedTerminal";

function setup() {
  let emitDrop: (event: FileDropEvent) => void = () => {};
  let emitData: (session: string, data: string) => void = () => {};
  let emitExit: (session: string) => void = () => {};
  const stopDrop = vi.fn();
  const onWrite = vi.fn().mockResolvedValue(undefined);
  const onCopyText = vi.fn().mockResolvedValue(undefined);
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
      onCopyText={onCopyText}
      onSubscribeData={async (handler) => {
        emitData = handler;
        return () => {};
      }}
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
    onCopyText,
    stopDrop,
    emit: (event: FileDropEvent) => act(() => emitDrop(event)),
    data: (chunk: string, session = "kleiber-s1") =>
      act(() => emitData(session, chunk)),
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
      onCopyText: vi.fn().mockResolvedValue(undefined),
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

function encodeUtf8Base64(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary);
}

describe("EmbeddedTerminal OSC 52 and clipboard shortcuts", () => {
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("forwards valid tmux and TUI OSC 52 writes to onCopyText including multi-line Unicode", async () => {
    const t = setup();
    await t.live();

    const multiline = "Línea 1: café 🚀\nLínea 2: niño ✨";
    t.data(`\x1b]52;;${encodeUtf8Base64(multiline)}\x07`);
    await waitFor(() => expect(t.onCopyText).toHaveBeenCalledWith(multiline));

    t.data(`\x1b]52;c;${encodeUtf8Base64("from-agent-tui")}\x1b\\`);
    await waitFor(() =>
      expect(t.onCopyText).toHaveBeenCalledWith("from-agent-tui"),
    );
    expect(t.onWrite).not.toHaveBeenCalled();
  });

  it("ignores OSC 52 read requests, oversized payloads, and malformed base64 without replying to the PTY", async () => {
    const t = setup();
    await t.live();

    t.data("\x1b]52;c;?\x07");
    t.data("\x1b]52;;?\x07");
    t.data("\x1b]52;c;!!!not-base64!!!\x07");
    t.data(`\x1b]52;c;${"QUFB".repeat(350_000)}\x07`); // > 1 MiB decoded
    // Feed a valid write afterwards so we know xterm flushed the earlier sequences.
    t.data(`\x1b]52;c;${encodeUtf8Base64("sentinel")}\x07`);

    await waitFor(() => expect(t.onCopyText).toHaveBeenCalledTimes(1));
    expect(t.onCopyText).toHaveBeenCalledWith("sentinel");
    expect(t.onWrite).not.toHaveBeenCalled();
  });

  it("ignores empty Cmd+C without interrupting the agent while preserving Ctrl+C and Shift+Enter", async () => {
    let customKeyHandler: ((event: KeyboardEvent) => boolean) | null = null;
    const origAttach = Terminal.prototype.attachCustomKeyEventHandler;
    vi.spyOn(
      Terminal.prototype,
      "attachCustomKeyEventHandler",
    ).mockImplementation(function (this: Terminal, handler) {
      customKeyHandler = handler;
      origAttach.call(this, handler);
    });

    const t = setup();
    await t.live();
    expect(customKeyHandler).not.toBeNull();
    const host = t.terminal.querySelector(".kleiber-xterm-host")!;

    // ⌘C with no selection: handled (returns false to xterm), neither copies nor writes to PTY.
    const emptyCmdC = new KeyboardEvent("keydown", {
      key: "c",
      metaKey: true,
    });
    expect(customKeyHandler!(emptyCmdC)).toBe(false);
    const copyEvent = new Event("copy", { bubbles: true, cancelable: true });
    act(() => {
      host.dispatchEvent(copyEvent);
    });
    expect(copyEvent.defaultPrevented).toBe(true);
    expect(t.onCopyText).not.toHaveBeenCalled();
    expect(t.onWrite).not.toHaveBeenCalled();

    // Shift+Enter still sends ESC+CR and suppresses xterm default handling.
    expect(
      customKeyHandler!(
        new KeyboardEvent("keydown", { key: "Enter", shiftKey: true }),
      ),
    ).toBe(false);
    expect(t.onWrite).toHaveBeenCalledWith("kleiber-s1", "\x1b\r");

    // Ctrl+C returns true so xterm.js handles it normally and emits ETX (\x03).
    expect(
      customKeyHandler!(
        new KeyboardEvent("keydown", { key: "c", ctrlKey: true }),
      ),
    ).toBe(true);
  });

  it("copies an active xterm selection on Cmd+C and native copy events without writing to the PTY", async () => {
    let customKeyHandler: ((event: KeyboardEvent) => boolean) | null = null;
    const origAttach = Terminal.prototype.attachCustomKeyEventHandler;
    vi.spyOn(
      Terminal.prototype,
      "attachCustomKeyEventHandler",
    ).mockImplementation(function (this: Terminal, handler) {
      customKeyHandler = handler;
      origAttach.call(this, handler);
    });
    vi.spyOn(Terminal.prototype, "hasSelection").mockReturnValue(true);
    vi.spyOn(Terminal.prototype, "getSelection").mockReturnValue(
      "Option-drag fallback\nSecond line 🚀",
    );

    const t = setup();
    await t.live();
    const host = t.terminal.querySelector(".kleiber-xterm-host")!;

    expect(
      customKeyHandler!(
        new KeyboardEvent("keydown", { key: "c", metaKey: true }),
      ),
    ).toBe(false);
    expect(
      customKeyHandler!(
        new KeyboardEvent("keyup", { key: "c", metaKey: true }),
      ),
    ).toBe(false);
    expect(t.onCopyText).toHaveBeenCalledTimes(1);
    expect(t.onCopyText).toHaveBeenCalledWith(
      "Option-drag fallback\nSecond line 🚀",
    );

    t.onCopyText.mockClear();
    const setData = vi.fn();
    const copyEvent = Object.assign(
      new Event("copy", { bubbles: true, cancelable: true }),
      { clipboardData: { setData } },
    );
    act(() => {
      host.dispatchEvent(copyEvent);
    });
    expect(copyEvent.defaultPrevented).toBe(true);
    expect(setData).toHaveBeenCalledWith(
      "text/plain",
      "Option-drag fallback\nSecond line 🚀",
    );
    expect(t.onCopyText).toHaveBeenCalledWith(
      "Option-drag fallback\nSecond line 🚀",
    );
    expect(t.onWrite).not.toHaveBeenCalled();
  });
});

describe("EmbeddedTerminal refit on layout changes", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it("throttles PTY resizes while a column is dragged and sends the final size", async () => {
    vi.spyOn(FitAddon.prototype, "fit").mockImplementation(() => {});
    let notify: () => void = () => {};
    let observing = false;
    const disconnect = vi.fn();
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: () => void) {
          notify = callback;
        }
        observe() {
          observing = true;
        }
        disconnect = disconnect;
      },
    );
    const onResize = vi.fn().mockResolvedValue(undefined);
    const view = render(
      <EmbeddedTerminal
        tmuxSession="kleiber-s1"
        effectiveTheme="dark"
        onAttach={vi.fn().mockResolvedValue(undefined)}
        onWrite={vi.fn().mockResolvedValue(undefined)}
        onResize={onResize}
        onDetach={vi.fn().mockResolvedValue(undefined)}
        onOpenUrl={vi.fn().mockResolvedValue(undefined)}
        onCopyText={vi.fn().mockResolvedValue(undefined)}
        onSubscribeData={async () => () => {}}
        onSubscribeExit={async () => () => {}}
        onSubscribeFileDrop={async () => () => {}}
      />,
    );
    await waitFor(() => expect(observing).toBe(true));
    vi.useFakeTimers();
    onResize.mockClear();

    for (let i = 0; i < 20; i += 1) notify();
    expect(onResize).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(80);
    expect(onResize).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(1000);
    expect(onResize).toHaveBeenCalledTimes(2);

    notify();
    notify();
    view.unmount();
    vi.advanceTimersByTime(1000);
    expect(disconnect).toHaveBeenCalled();
    expect(onResize).toHaveBeenCalledTimes(3);
  });
});
