/**
 * Native file drag-and-drop over the webview. Coordinates are CSS pixels
 * relative to the viewport; `paths` are absolute local file system paths.
 */
export type FileDropEvent =
  | { type: "over"; x: number; y: number }
  | { type: "drop"; paths: string[]; x: number; y: number }
  | { type: "leave" };

/** ASCII punctuation and spaces a POSIX shell may interpret. Non-ASCII is literal. */
const SHELL_SPECIAL = /(?![A-Za-z0-9_\-./,:@%+=])[ -~]/g;

const CONTROL_CHARS = /[\x00-\x1f\x7f]/g;

const NAMED_ESCAPES: Record<string, string> = {
  "\n": "\\n",
  "\r": "\\r",
  "\t": "\\t",
};

/**
 * Escapes one path the way macOS terminals do on drag-and-drop (backslashes),
 * which CLI agents recognize as file attachments. Control characters cannot be
 * backslash-escaped, so those paths use ANSI-C `$'…'` quoting instead.
 */
export function escapeShellPath(path: string): string {
  if (path.search(CONTROL_CHARS) === -1) {
    return path.replace(SHELL_SPECIAL, "\\$&");
  }
  const quoted = path
    .replace(/[\\']/g, "\\$&")
    .replace(
      CONTROL_CHARS,
      (char) =>
        NAMED_ESCAPES[char] ??
        `\\x${char.charCodeAt(0).toString(16).padStart(2, "0")}`,
    );
  return `$'${quoted}'`;
}

/**
 * Text to insert at the terminal cursor for a drop: escaped paths separated by
 * spaces, with a trailing space so typing or a further drop stays separated.
 */
export function formatDroppedPaths(paths: string[]): string {
  return paths
    .filter((path) => path !== "")
    .map((path) => `${escapeShellPath(path)} `)
    .join("");
}
