import { describe, expect, it } from "vitest";
import type { TaskRowPresentation } from "./conductorStage";
import type { Task } from "./portfolio";
import type { SessionRecord } from "./session";
import {
  cycleIndex,
  matchShortcut,
  resolveNewTabIntent,
  SHORTCUT_REFERENCE,
  type KeyChord,
} from "./shortcuts";

function chord(overrides: Partial<KeyChord>): KeyChord {
  return {
    key: "",
    code: "",
    metaKey: true,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    ...overrides,
  };
}

describe("matchShortcut", () => {
  it("selects projects with Cmd+1..9 and tabs with Cmd+Ctrl+1..9 by physical key", () => {
    for (let n = 1; n <= 9; n += 1) {
      expect(
        matchShortcut(chord({ key: String(n), code: `Digit${n}` })),
      ).toEqual({ type: "select_project", index: n - 1 });
      expect(
        matchShortcut(
          chord({ key: String(n), code: `Digit${n}`, ctrlKey: true }),
        ),
      ).toEqual({ type: "select_tab", index: n - 1 });
      // macOS keeps Cmd+Shift+digit for screenshots.
      expect(
        matchShortcut(chord({ key: "!", code: `Digit${n}`, shiftKey: true })),
      ).toBeNull();
      // Without Command the chord belongs to the PTY.
      expect(
        matchShortcut(
          chord({ code: `Digit${n}`, metaKey: false, ctrlKey: true }),
        ),
      ).toBeNull();
    }
    expect(matchShortcut(chord({ key: "0", code: "Digit0" }))).toBeNull();
  });

  it("cycles tabs with Cmd+Shift+[ and Cmd+Shift+]", () => {
    expect(
      matchShortcut(chord({ key: "{", code: "BracketLeft", shiftKey: true })),
    ).toEqual({ type: "cycle_tab", step: -1 });
    expect(
      matchShortcut(chord({ key: "}", code: "BracketRight", shiftKey: true })),
    ).toEqual({ type: "cycle_tab", step: 1 });
    expect(matchShortcut(chord({ key: "[", code: "BracketLeft" }))).toBeNull();
  });

  it.each([
    ["k", "toggle_palette"],
    ["t", "new_tab"],
    ["w", "close_tab"],
    ["b", "toggle_sidebar"],
    [",", "toggle_settings"],
    ["/", "toggle_shortcuts"],
  ])("maps Cmd+%s to %s", (key, type) => {
    expect(matchShortcut(chord({ key }))).toEqual({ type });
  });

  it("opens the reference with Cmd+? on any layout", () => {
    expect(matchShortcut(chord({ key: "?", shiftKey: true }))).toEqual({
      type: "toggle_shortcuts",
    });
  });

  it("reads Cmd+/ typed as Shift+7 on a Spanish keyboard", () => {
    expect(
      matchShortcut(chord({ key: "/", code: "Digit7", shiftKey: true })),
    ).toEqual({ type: "toggle_shortcuts" });
  });

  it("never claims Ctrl or Option chords, so the PTY receives them", () => {
    for (const key of ["k", "t", "w", "b", ",", "/"]) {
      expect(
        matchShortcut(chord({ key, metaKey: false, ctrlKey: true })),
      ).toBeNull();
      expect(matchShortcut(chord({ key, ctrlKey: true }))).toBeNull();
      expect(matchShortcut(chord({ key, altKey: true }))).toBeNull();
      expect(matchShortcut(chord({ key, metaKey: false }))).toBeNull();
    }
  });

  it("leaves system and clipboard shortcuts alone", () => {
    for (const key of ["q", "h", "m", "c", "v", "x", "a", "z"]) {
      expect(matchShortcut(chord({ key }))).toBeNull();
    }
    expect(matchShortcut(chord({ key: "t", shiftKey: true }))).toBeNull();
  });
});

describe("cycleIndex", () => {
  it("wraps around in both directions", () => {
    expect(cycleIndex(0, -1, 3)).toBe(2);
    expect(cycleIndex(2, 1, 3)).toBe(0);
    expect(cycleIndex(0, 1, 3)).toBe(1);
  });

  it("enters from the matching end when no tab is active", () => {
    expect(cycleIndex(-1, 1, 3)).toBe(0);
    expect(cycleIndex(-1, -1, 3)).toBe(2);
  });

  it("is a no-op without tabs", () => {
    expect(cycleIndex(-1, 1, 0)).toBeNull();
  });
});

describe("resolveNewTabIntent", () => {
  const row = (
    status: Task["status"],
    session: SessionRecord["status"] | null = null,
  ) =>
    ({
      task: { id: "t1", project_id: "p1", status },
      latestSession: session ? { status: session } : null,
    }) as unknown as TaskRowPresentation;

  it("launches the selected idle task of the active project", () => {
    expect(resolveNewTabIntent(row("todo"), "p1")).toBe("launch");
    expect(resolveNewTabIntent(row("backlog"), "p1")).toBe("launch");
    expect(resolveNewTabIntent(row("in_progress", "failed"), "p1")).toBe(
      "launch",
    );
  });

  it("opens the new task dialog when there is nothing safe to launch", () => {
    expect(resolveNewTabIntent(null, "p1")).toBe("new_task");
    expect(resolveNewTabIntent(row("todo"), "p2")).toBe("new_task");
    expect(resolveNewTabIntent(row("in_progress", "running"), "p1")).toBe(
      "new_task",
    );
    expect(resolveNewTabIntent(row("done"), "p1")).toBe("new_task");
    expect(resolveNewTabIntent(row("awaiting_decision"), "p1")).toBe(
      "new_task",
    );
    expect(resolveNewTabIntent(row("verification"), "p1")).toBe("new_task");
  });
});

describe("SHORTCUT_REFERENCE", () => {
  it("documents every action with unique key labels", () => {
    const keys = SHORTCUT_REFERENCE.map((entry) => entry.keys);
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys).toEqual(
      expect.arrayContaining(["⌘1 – ⌘9", "⌘⌃1 – ⌘⌃9", "⌘K", "⌘/"]),
    );
  });
});
