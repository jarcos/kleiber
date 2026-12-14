/**
 * Global keyboard shortcuts. Only Command chords are claimed: Control and Option
 * sequences without Command belong to the embedded terminal's PTY.
 */
import type { TaskRowPresentation } from "./conductorStage";

export type ShortcutAction =
  | { type: "select_project"; index: number }
  | { type: "select_tab"; index: number }
  | { type: "cycle_tab"; step: 1 | -1 }
  | { type: "new_tab" }
  | { type: "close_tab" }
  | { type: "toggle_sidebar" }
  | { type: "toggle_palette" }
  | { type: "toggle_settings" }
  | { type: "toggle_shortcuts" };

export interface KeyChord {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

export interface ShortcutReference {
  keys: string;
  label: string;
}

export const SHORTCUT_REFERENCE: ShortcutReference[] = [
  { keys: "⌘1 – ⌘9", label: "Select project 1–9 in sidebar order" },
  { keys: "⌘⌃1 – ⌘⌃9", label: "Select tab 1–9 of the active project" },
  { keys: "⌘⇧[", label: "Previous tab" },
  { keys: "⌘⇧]", label: "Next tab" },
  { keys: "⌘T", label: "Start the selected task, or create a new one" },
  { keys: "⌘W", label: "Close the dialog or the exited tab" },
  { keys: "⌘B", label: "Show or hide the sidebar" },
  { keys: "⌘K", label: "Command Palette" },
  { keys: "⌘,", label: "Settings" },
  { keys: "⌘/", label: "Keyboard shortcuts (also ⌘?)" },
];

const LETTER_ACTIONS: Record<string, ShortcutAction> = {
  k: { type: "toggle_palette" },
  t: { type: "new_tab" },
  w: { type: "close_tab" },
  b: { type: "toggle_sidebar" },
  ",": { type: "toggle_settings" },
};

export function matchShortcut(chord: KeyChord): ShortcutAction | null {
  if (!chord.metaKey || chord.altKey) return null;

  // Physical codes keep digits and brackets working across keyboard layouts.
  const digit = /^Digit([1-9])$/.exec(chord.code)?.[1];
  // Shift+digit is left alone: macOS takes it for screenshots.
  if (digit && !chord.shiftKey) {
    return {
      type: chord.ctrlKey ? "select_tab" : "select_project",
      index: Number(digit) - 1,
    };
  }
  if (chord.ctrlKey) return null;
  if (chord.shiftKey && chord.code === "BracketLeft") {
    return { type: "cycle_tab", step: -1 };
  }
  if (chord.shiftKey && chord.code === "BracketRight") {
    return { type: "cycle_tab", step: 1 };
  }
  // Some layouts need Shift to type "/" or "?".
  if (chord.key === "/" || chord.key === "?") {
    return { type: "toggle_shortcuts" };
  }
  if (chord.shiftKey) return null;
  return LETTER_ACTIONS[chord.key.toLowerCase()] ?? null;
}

/** Index of the neighbouring tab, wrapping around; `current` is -1 when none is active. */
export function cycleIndex(
  current: number,
  step: 1 | -1,
  count: number,
): number | null {
  if (count === 0) return null;
  if (current < 0) return step === 1 ? 0 : count - 1;
  return (current + step + count) % count;
}

/** A keystroke only launches an agent for an idle, unblocked task in plain sight. */
export function resolveNewTabIntent(
  row: TaskRowPresentation | null,
  activeProjectId: string | null,
): "launch" | "new_task" {
  const launchable =
    row !== null &&
    row.task.project_id === activeProjectId &&
    (row.task.status === "todo" ||
      row.task.status === "backlog" ||
      row.task.status === "in_progress") &&
    row.latestSession?.status !== "running";
  return launchable ? "launch" : "new_task";
}
