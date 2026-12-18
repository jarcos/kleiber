import { useCallback, useEffect, useRef, useState } from "react";
import type { SystemPort } from "../application/systemPort";
import {
  DEFAULT_LAYOUT,
  normalizeLayout,
  resizePanel,
  type LayoutSettings,
  type PanelId,
} from "../domain/layout";

/** Loads and persists collapsed panels and column widths. */
export function useLayout(
  system: Pick<SystemPort, "getLayout" | "saveLayout">,
  onError: (error: unknown) => void,
) {
  const [layout, setLayout] = useState<LayoutSettings>(DEFAULT_LAYOUT);
  const layoutRef = useRef(layout);
  const changedRef = useRef(false);
  const onErrorRef = useRef(onError);
  onErrorRef.current = onError;

  const apply = useCallback((next: LayoutSettings) => {
    layoutRef.current = next;
    setLayout(next);
  }, []);

  useEffect(() => {
    let active = true;
    system
      .getLayout()
      .then((stored) => {
        if (active && !changedRef.current) apply(normalizeLayout(stored));
      })
      .catch((err: unknown) => {
        if (active) onErrorRef.current(err);
      });
    return () => {
      active = false;
    };
  }, [system, apply]);

  const persist = useCallback(() => {
    system
      .saveLayout(layoutRef.current)
      .catch((err: unknown) => onErrorRef.current(err));
  }, [system]);

  /** Applies a width while dragging without touching the disk. */
  const preview = useCallback(
    (panel: PanelId, width: number) => {
      changedRef.current = true;
      apply(resizePanel(layoutRef.current, panel, width));
    },
    [apply],
  );

  /** Persists whatever the layout is now (end of a drag or key press). */
  const commit = useCallback(() => {
    changedRef.current = true;
    persist();
  }, [persist]);

  /** Applies a discrete change (toggle, reset, nudge) and persists it. */
  const change = useCallback(
    (transform: (layout: LayoutSettings) => LayoutSettings) => {
      changedRef.current = true;
      apply(transform(layoutRef.current));
      persist();
    },
    [apply, persist],
  );

  return { layout, preview, commit, change };
}
