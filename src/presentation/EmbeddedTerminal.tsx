import { useContext, useEffect, useRef, useState, type CSSProperties } from "react";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal } from "@xterm/xterm";
import {
  DEFAULT_TERMINAL_FONT_STACK,
  fontStack,
  resolveTerminalTheme,
  type TerminalAppearance,
} from "../domain/appearance";
import { resolveCustomTerminalKeySequence } from "../domain/session";
import { decodeOsc52Write } from "../domain/terminalClipboard";
import { throttle, type Throttled } from "../domain/throttle";
import { formatDroppedPaths, type FileDropEvent } from "../domain/terminalDrop";
import { TerminalAppearanceContext } from "./appearanceContext";

const REFIT_INTERVAL_MS = 80;

export interface EmbeddedTerminalProps {
  tmuxSession: string;
  effectiveTheme: "dark" | "light";
  onAttach: (tmuxSession: string, cols: number, rows: number) => Promise<void>;
  onWrite: (tmuxSession: string, data: string) => Promise<void>;
  onResize: (tmuxSession: string, cols: number, rows: number) => Promise<void>;
  onDetach: (tmuxSession: string) => Promise<void>;
  onOpenUrl: (url: string) => Promise<void>;
  onCopyText: (text: string) => Promise<void>;
  onSubscribeData: (
    handler: (session: string, data: string) => void,
  ) => Promise<() => void>;
  onSubscribeExit: (handler: (session: string) => void) => Promise<() => void>;
  onSubscribeFileDrop: (
    handler: (event: FileDropEvent) => void,
  ) => Promise<() => void>;
}

function typography(prefs: TerminalAppearance) {
  return {
    fontFamily: fontStack(prefs.fontFamily, DEFAULT_TERMINAL_FONT_STACK),
    fontSize: prefs.fontSize,
    lineHeight: prefs.lineHeight,
  };
}

export function EmbeddedTerminal({
  tmuxSession,
  effectiveTheme,
  onAttach,
  onWrite,
  onResize,
  onDetach,
  onOpenUrl,
  onCopyText,
  onSubscribeData,
  onSubscribeExit,
  onSubscribeFileDrop,
}: EmbeddedTerminalProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<Terminal | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const prefs = useContext(TerminalAppearanceContext);
  const palette = resolveTerminalTheme(prefs.colorPreset, effectiveTheme);
  const callbacksRef = useRef({
    onAttach,
    onWrite,
    onResize,
    onDetach,
    onOpenUrl,
    onCopyText,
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
    onCopyText,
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
    if (termRef.current) termRef.current.options.theme = palette;
  }, [palette]);

  // Restyle the live terminal, then refit so the PTY learns its new grid.
  useEffect(() => {
    const term = termRef.current;
    if (!term) return;
    const next = typography(prefs);
    if (
      term.options.fontFamily === next.fontFamily &&
      term.options.fontSize === next.fontSize &&
      term.options.lineHeight === next.lineHeight
    ) {
      return;
    }
    Object.assign(term.options, next);
    try {
      fitRef.current?.fit();
      if (term.cols > 0 && term.rows > 0) {
        void callbacksRef.current
          .onResize(tmuxSession, term.cols, term.rows)
          .catch(() => {});
      }
    } catch {
      // Ignore transient layout measurements while hidden.
    }
  }, [prefs.fontFamily, prefs.fontSize, prefs.lineHeight, tmuxSession]);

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
    let refit: Throttled | null = null;

    const term = new Terminal({
      cursorBlink: true,
      scrollback: 5000,
      ...typography(prefs),
      minimumContrastRatio: 4.5,
      macOptionClickForcesSelection: true,
      theme: palette,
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
    fitRef.current = fitAddon;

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

    const osc52Disposable = term.parser.registerOscHandler(52, (data) => {
      const decoded = decodeOsc52Write(data);
      if (decoded !== null) {
        void callbacksRef.current.onCopyText(decoded).catch(() => {});
      }
      return true;
    });

    const handleDomCopy = (event: ClipboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      const selectedText = term.hasSelection() ? term.getSelection() : "";
      if (selectedText.length > 0) {
        event.clipboardData?.setData("text/plain", selectedText);
        void callbacksRef.current.onCopyText(selectedText).catch(() => {});
      }
    };
    container.addEventListener("copy", handleDomCopy, true);

    term.attachCustomKeyEventHandler((event) => {
      const selectedText = term.hasSelection() ? term.getSelection() : "";
      const decision = resolveCustomTerminalKeySequence(
        event.type,
        event.key,
        event.shiftKey,
        event.ctrlKey,
        event.metaKey,
        event.altKey,
        selectedText.length > 0,
      );
      if (decision.handled) {
        if (decision.copySelection && selectedText.length > 0) {
          void callbacksRef.current.onCopyText(selectedText).catch(() => {});
        }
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
      // Dragging a column fires this continuously; refit at a steady pace and
      // always once more for the final size.
      refit = throttle(() => {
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
      }, REFIT_INTERVAL_MS);
      observer = new ResizeObserver(refit);
      observer.observe(container);
    }

    return () => {
      disposed = true;
      observer?.disconnect();
      refit?.cancel();
      container.removeEventListener("copy", handleDomCopy, true);
      osc52Disposable.dispose();
      dataDisposable.dispose();
      unlistenData?.();
      unlistenExit?.();
      termRef.current = null;
      fitRef.current = null;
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
      style={{ "--term-bg": palette.background } as CSSProperties}
      onClick={() => termRef.current?.focus()}
    >
      {attachError && (
        <div className="border-b border-[var(--amber)]/30 bg-[var(--bg-emblem)] px-3.5 py-2 text-ui-11h text-[var(--amber)]">
          {attachError}
        </div>
      )}
      <div className="flex-1 min-h-0 overflow-hidden bg-[var(--term-bg)] p-3">
        <div ref={hostRef} className="kleiber-xterm-host" />
      </div>
      {isDropTarget && (
        <div
          data-testid="terminal-drop-overlay"
          className="pointer-events-none absolute inset-1.5 z-10 flex items-center justify-center rounded-[8px] border-2 border-dashed border-[var(--blue)] bg-[var(--bg-window)]/70 text-ui-12 font-medium text-[var(--blue)]"
        >
          Drop to insert file paths
        </div>
      )}
    </div>
  );
}
