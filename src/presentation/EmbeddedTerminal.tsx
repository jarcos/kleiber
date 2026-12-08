import { useEffect, useRef, useState } from "react";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal, type ITheme } from "@xterm/xterm";
import { resolveCustomTerminalKeySequence } from "../domain/session";
import { formatDroppedPaths, type FileDropEvent } from "../domain/terminalDrop";

export interface EmbeddedTerminalProps {
  tmuxSession: string;
  effectiveTheme: "dark" | "light";
  onAttach: (tmuxSession: string, cols: number, rows: number) => Promise<void>;
  onWrite: (tmuxSession: string, data: string) => Promise<void>;
  onResize: (tmuxSession: string, cols: number, rows: number) => Promise<void>;
  onDetach: (tmuxSession: string) => Promise<void>;
  onOpenUrl: (url: string) => Promise<void>;
  onSubscribeData: (
    handler: (session: string, data: string) => void,
  ) => Promise<() => void>;
  onSubscribeExit: (handler: (session: string) => void) => Promise<() => void>;
  onSubscribeFileDrop: (
    handler: (event: FileDropEvent) => void,
  ) => Promise<() => void>;
}

const DARK_XTERM_THEME: ITheme = {
  background: "#151515",
  foreground: "#f5f5f5",
  cursor: "#f5f5f5",
  cursorAccent: "#151515",
  selectionBackground: "#388bfd55",
  black: "#1c1c1c",
  red: "#f85149",
  green: "#3fb950",
  yellow: "#d29922",
  blue: "#58a6ff",
  magenta: "#bc8cff",
  cyan: "#39c5cf",
  white: "#e5e5e5",
  brightBlack: "#8b949e",
  brightRed: "#ff7b72",
  brightGreen: "#56d364",
  brightYellow: "#e3b341",
  brightBlue: "#79c0ff",
  brightMagenta: "#d2a8ff",
  brightCyan: "#56d4dd",
  brightWhite: "#ffffff",
};

const LIGHT_XTERM_THEME: ITheme = {
  background: "#ffffff",
  foreground: "#141416",
  cursor: "#141416",
  cursorAccent: "#ffffff",
  selectionBackground: "#2563eb33",
  black: "#18181b",
  red: "#b91c1c",
  green: "#15803d",
  yellow: "#a16207",
  blue: "#1d4ed8",
  magenta: "#6d28d9",
  cyan: "#0e7490",
  white: "#3f3f46",
  brightBlack: "#52525b",
  brightRed: "#991b1b",
  brightGreen: "#166534",
  brightYellow: "#854d0e",
  brightBlue: "#1e40af",
  brightMagenta: "#5b21b6",
  brightCyan: "#155e75",
  brightWhite: "#27272a",
};

export function EmbeddedTerminal({
  tmuxSession,
  effectiveTheme,
  onAttach,
  onWrite,
  onResize,
  onDetach,
  onOpenUrl,
  onSubscribeData,
  onSubscribeExit,
  onSubscribeFileDrop,
}: EmbeddedTerminalProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<Terminal | null>(null);
  const callbacksRef = useRef({
    onAttach,
    onWrite,
    onResize,
    onDetach,
    onOpenUrl,
    onSubscribeData,
    onSubscribeExit,
    onSubscribeFileDrop,
  });
  callbacksRef.current = {
    onAttach,
    onWrite,
    onResize,
    onDetach,
    onOpenUrl,
    onSubscribeData,
    onSubscribeExit,
    onSubscribeFileDrop,
  };
  const rootRef = useRef<HTMLDivElement | null>(null);
  const [isDropTarget, setDropTarget] = useState(false);
  const [status, setStatus] = useState<"connecting" | "live" | "exited">(
    "connecting",
  );
  const [attachError, setAttachError] = useState<string | null>(null);

  useEffect(() => {
    if (termRef.current) {
      termRef.current.options.theme =
        effectiveTheme === "light" ? LIGHT_XTERM_THEME : DARK_XTERM_THEME;
    }
  }, [effectiveTheme]);

  useEffect(() => {
    if (status !== "live") return;
    let disposed = false;
    let unlisten: (() => void) | null = null;

    // Native drops are window-wide; hit-testing also respects overlays on top.
    const isOverTerminal = (x: number, y: number) =>
      rootRef.current?.contains(document.elementFromPoint(x, y)) ?? false;

    void callbacksRef.current
      .onSubscribeFileDrop((event) => {
        if (disposed) return;
        if (event.type === "over") {
          setDropTarget(isOverTerminal(event.x, event.y));
          return;
        }
        setDropTarget(false);
        if (event.type !== "drop" || !isOverTerminal(event.x, event.y)) return;
        const text = formatDroppedPaths(event.paths);
        const term = termRef.current;
        if (!text || !term) return;
        // paste() honors bracketed-paste mode and flows through onData to the PTY.
        term.paste(text);
        term.focus();
      })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => {});

    return () => {
      disposed = true;
      unlisten?.();
      setDropTarget(false);
    };
  }, [status, tmuxSession]);

  useEffect(() => {
    const container = hostRef.current;
    if (!container) return;

    let disposed = false;
    let unlistenData: (() => void) | null = null;
    let unlistenExit: (() => void) | null = null;
    let observer: ResizeObserver | null = null;

    const term = new Terminal({
      cursorBlink: true,
      scrollback: 5000,
      fontSize: 12,
      lineHeight: 1.32,
      minimumContrastRatio: 4.5,
      fontFamily: '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace',
      theme: effectiveTheme === "light" ? LIGHT_XTERM_THEME : DARK_XTERM_THEME,
      allowProposedApi: false,
    });
    const fitAddon = new FitAddon();
    term.loadAddon(fitAddon);
    term.loadAddon(
      new WebLinksAddon((_event, uri) => {
        void callbacksRef.current.onOpenUrl(uri).catch(() => {});
      }),
    );
    termRef.current = term;

    try {
      term.open(container);
      fitAddon.fit();
      term.focus();
    } catch {
      // Fallback safely in headless test DOMs without a 2D canvas.
    }

    const dataDisposable = term.onData((chunk) => {
      void callbacksRef.current.onWrite(tmuxSession, chunk).catch(() => {});
    });

    term.attachCustomKeyEventHandler((event) => {
      const decision = resolveCustomTerminalKeySequence(
        event.type,
        event.key,
        event.shiftKey,
        event.ctrlKey,
        event.metaKey,
      );
      if (decision.handled) {
        if (decision.sequence) {
          void callbacksRef.current
            .onWrite(tmuxSession, decision.sequence)
            .catch(() => {});
        }
        return false;
      }
      return true;
    });

    const cols = Math.max(40, term.cols || 96);
    const rows = Math.max(12, term.rows || 28);

    setStatus("connecting");
    setAttachError(null);

    void Promise.all([
      callbacksRef.current.onSubscribeData((session, data) => {
        if (!disposed && session === tmuxSession) {
          term.write(data);
        }
      }),
      callbacksRef.current.onSubscribeExit((session) => {
        if (!disposed && session === tmuxSession) {
          setStatus("exited");
        }
      }),
    ])
      .then(([stopData, stopExit]) => {
        if (disposed) {
          stopData();
          stopExit();
          return;
        }
        unlistenData = stopData;
        unlistenExit = stopExit;
        return callbacksRef.current.onAttach(tmuxSession, cols, rows);
      })
      .then(() => {
        if (!disposed) {
          setStatus("live");
          try {
            fitAddon.fit();
            if (term.cols > 0 && term.rows > 0) {
              void callbacksRef.current
                .onResize(tmuxSession, term.cols, term.rows)
                .catch(() => {});
            }
          } catch {
            // Ignore transient fit measurement errors.
          }
        }
      })
      .catch((err: unknown) => {
        if (!disposed) {
          setAttachError(
            typeof err === "string"
              ? err
              : err instanceof Error
                ? err.message
                : "Failed to attach PTY",
          );
          setStatus("exited");
        }
      });

    if (typeof ResizeObserver !== "undefined") {
      observer = new ResizeObserver(() => {
        if (disposed) return;
        try {
          fitAddon.fit();
          if (term.cols > 0 && term.rows > 0) {
            void callbacksRef.current
              .onResize(tmuxSession, term.cols, term.rows)
              .catch(() => {});
          }
        } catch {
          // Ignore transient layout measurements while hidden.
        }
      });
      observer.observe(container);
    }

    return () => {
      disposed = true;
      observer?.disconnect();
      dataDisposable.dispose();
      unlistenData?.();
      unlistenExit?.();
      termRef.current = null;
      term.dispose();
      void callbacksRef.current.onDetach(tmuxSession).catch(() => {});
    };
  }, [tmuxSession]);

  return (
    <div
      ref={rootRef}
      data-testid="embedded-pty-terminal"
      data-status={status}
      className="relative flex flex-1 min-h-0 flex-col overflow-hidden bg-[var(--bg-window)]"
      onClick={() => termRef.current?.focus()}
    >
      {attachError && (
        <div className="border-b border-[var(--amber)]/30 bg-[var(--bg-emblem)] px-3.5 py-2 text-[11.5px] text-[var(--amber)]">
          {attachError}
        </div>
      )}
      <div className="flex-1 min-h-0 overflow-hidden bg-[var(--bg-window)] p-3">
        <div ref={hostRef} className="kleiber-xterm-host" />
      </div>
      {isDropTarget && (
        <div
          data-testid="terminal-drop-overlay"
          className="pointer-events-none absolute inset-1.5 z-10 flex items-center justify-center rounded-[8px] border-2 border-dashed border-[var(--blue)] bg-[var(--bg-window)]/70 text-[12px] font-medium text-[var(--blue)]"
        >
          Drop to insert file paths
        </div>
      )}
    </div>
  );
}
