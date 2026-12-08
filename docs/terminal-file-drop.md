# Terminal file drag-and-drop

Dropping one or more local files onto an embedded terminal inserts their shell-escaped,
space-separated paths at the cursor.

## Options evaluated

| Option | Verdict |
| --- | --- |
| Tauri v2 native `onDragDropEvent` + `xterm.paste()` | **Chosen.** Delivers absolute paths and reaches tmux through the existing PTY write path. |
| DOM `dragover` / `drop` events | Rejected. A DOM `File` exposes no local path, and it requires disabling Tauri's native handler. |
| tmux plugins or `tmux send-keys` | Rejected. tmux never sees the OS drag, and `send-keys` would bypass the PTY already attached. |

## Flow

1. `TauriSystemAdapter.onFileDrop` translates native events into the domain `FileDropEvent`.
2. `EmbeddedTerminal` hit-tests the cursor with `document.elementFromPoint`, so only the
   terminal actually under the pointer reacts (a dialog on top takes precedence).
3. `formatDroppedPaths` escapes each path.
4. `xterm.paste()` honors bracketed-paste mode, then writes to the PTY attached to tmux.

## Details worth keeping

- Paths use backslash escaping, as macOS terminals do, so CLI agents can recognize them.
  Paths containing control characters use `$'…'` quoting so a newline never submits a prompt.
- A trailing space follows the last path so typing or a further drop stays separated.
- On macOS, `wry` reports drag positions in logical points (CSS pixels) although Tauri types
  them as `PhysicalPosition`. Do not divide by `devicePixelRatio`. Revisit this if Kleiber
  ships on another platform.
- `dragDropEnabled: true` keeps the webview from navigating to a dropped file.
- Exited sessions do not accept drops.
