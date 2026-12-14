import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  DEFAULT_APPEARANCE,
  type TerminalAppearance,
} from "../domain/appearance";
import { TerminalAppearanceContext } from "./appearanceContext";
import { EmbeddedTerminal } from "./EmbeddedTerminal";

const xterm = vi.hoisted(() => ({
  instances: [] as { options: Record<string, unknown>; cols: number; rows: number }[],
}));

vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    cols = 100;
    rows = 30;
    options: Record<string, unknown>;
    constructor(options: Record<string, unknown>) {
      this.options = { ...options };
      xterm.instances.push(this);
    }
    loadAddon(addon: { terminal?: unknown }) {
      addon.terminal = this;
    }
    open() {}
    focus() {}
    write() {}
    dispose() {}
    hasSelection() {
      return false;
    }
    getSelection() {
      return "";
    }
    parser = {
      registerOscHandler() {
        return { dispose() {} };
      },
    };
    onData() {
      return { dispose() {} };
    }
    attachCustomKeyEventHandler() {}
  },
}));
// Mimics fitting a fixed container: bigger cells yield fewer columns and rows.
vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    terminal?: (typeof xterm.instances)[number];
    fit() {
      const t = this.terminal!;
      const size = t.options.fontSize as number;
      t.cols = Math.floor(1200 / size);
      t.rows = Math.floor(360 / (size * (t.options.lineHeight as number)));
    }
  },
}));
vi.mock("@xterm/addon-web-links", () => ({ WebLinksAddon: class {} }));

const onAttach = vi.fn().mockResolvedValue(undefined);
const onDetach = vi.fn().mockResolvedValue(undefined);
const onResize = vi.fn().mockResolvedValue(undefined);
const noop = async () => () => {};

function view(
  prefs: TerminalAppearance,
  theme: "dark" | "light" = "dark",
  tmuxSession = "kleiber-s1",
) {
  return (
    <TerminalAppearanceContext.Provider value={prefs}>
      <EmbeddedTerminal
        key={tmuxSession}
        tmuxSession={tmuxSession}
        effectiveTheme={theme}
        onAttach={onAttach}
        onWrite={vi.fn()}
        onResize={onResize}
        onDetach={onDetach}
        onOpenUrl={vi.fn()}
        onCopyText={vi.fn()}
        onSubscribeData={noop}
        onSubscribeExit={noop}
        onSubscribeFileDrop={noop}
      />
    </TerminalAppearanceContext.Provider>
  );
}

const live = () =>
  waitFor(() =>
    expect(screen.getByTestId("embedded-pty-terminal")).toHaveAttribute(
      "data-status",
      "live",
    ),
  );

describe("EmbeddedTerminal appearance", () => {
  beforeEach(() => {
    xterm.instances.length = 0;
    vi.clearAllMocks();
  });

  it("starts with the configured typography and palette", async () => {
    render(
      view(
        {
          fontFamily: "Monaco",
          fontSize: 15,
          lineHeight: 1.5,
          colorPreset: "dracula",
        },
        "light",
      ),
    );
    await live();
    const options = xterm.instances[0]!.options;
    expect(options.fontFamily).toMatch(/^"Monaco", "JetBrains Mono"/);
    expect(options).toMatchObject({
      fontSize: 15,
      lineHeight: 1.5,
      minimumContrastRatio: 4.5,
      macOptionClickForcesSelection: true,
      theme: { background: "#fffbeb" },
    });
  });

  it("restyles and refits the running session without re-attaching", async () => {
    const prefs = DEFAULT_APPEARANCE.terminal;
    const { rerender } = render(view(prefs));
    await live();
    onResize.mockClear();

    rerender(view({ ...prefs, fontSize: 20, fontFamily: "Menlo" }));

    expect(onResize).toHaveBeenCalledWith("kleiber-s1", 60, 13);
    expect(xterm.instances).toHaveLength(1);
    expect(xterm.instances[0]!.options.fontSize).toBe(20);
    expect(onAttach).toHaveBeenCalledTimes(1);
    expect(onDetach).not.toHaveBeenCalled();
  });

  it("repaints the palette without resizing the PTY", async () => {
    const prefs = DEFAULT_APPEARANCE.terminal;
    const { rerender } = render(view(prefs));
    await live();
    onResize.mockClear();

    rerender(view({ ...prefs, colorPreset: "solarized" }));
    expect(xterm.instances[0]!.options.theme).toMatchObject({
      background: "#002b36",
    });
    expect(screen.getByTestId("embedded-pty-terminal").style.getPropertyValue("--term-bg")).toBe(
      "#002b36",
    );
    expect(onResize).not.toHaveBeenCalled();
  });

  it("applies appearance settings to whichever terminal tab is active after switching sessions", async () => {
    const prefs = DEFAULT_APPEARANCE.terminal;
    const { rerender } = render(view(prefs, "dark", "kleiber-s1"));
    await live();

    // Switch to a second concurrent session and change typography + color preset.
    rerender(view(prefs, "dark", "kleiber-s2"));
    await live();
    expect(onDetach).toHaveBeenCalledWith("kleiber-s1");
    onResize.mockClear();

    rerender(
      view(
        { ...prefs, fontSize: 18, colorPreset: "dracula" },
        "dark",
        "kleiber-s2",
      ),
    );
    expect(onResize).toHaveBeenCalledWith("kleiber-s2", 66, 15);
    expect(onResize).not.toHaveBeenCalledWith(
      "kleiber-s1",
      expect.any(Number),
      expect.any(Number),
    );
    expect(xterm.instances[1]!.options.fontSize).toBe(18);
    expect(xterm.instances[1]!.options.theme).toMatchObject({
      background: "#282a36",
    });
  });
});
