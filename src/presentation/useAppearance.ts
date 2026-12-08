import { useCallback, useEffect, useRef, useState } from "react";
import type { SystemPort } from "../application/systemPort";
import {
  DEFAULT_APPEARANCE,
  normalizeAppearance,
  uiCssVariables,
  type AppearanceSettings,
  type EffectiveTheme,
} from "../domain/appearance";
import { resolveEffectiveTheme } from "../domain/settings";

/** Loads, applies to the document, and persists the appearance preferences. */
export function useAppearance(
  system: Pick<SystemPort, "getAppearance" | "saveAppearance">,
  onError: (error: unknown) => void,
) {
  const [appearance, setAppearance] =
    useState<AppearanceSettings>(DEFAULT_APPEARANCE);
  const [effectiveTheme, setEffectiveTheme] = useState<EffectiveTheme>("dark");
  const changedRef = useRef(false);
  const onErrorRef = useRef(onError);
  onErrorRef.current = onError;

  useEffect(() => {
    let active = true;
    system
      .getAppearance()
      .then((stored) => {
        if (active && !changedRef.current) {
          setAppearance(normalizeAppearance(stored));
        }
      })
      .catch((err: unknown) => {
        if (active) onErrorRef.current(err);
      });
    return () => {
      active = false;
    };
  }, [system]);

  useEffect(() => {
    const mq =
      typeof window.matchMedia === "function"
        ? window.matchMedia("(prefers-color-scheme: dark)")
        : null;
    const apply = () => {
      const effective = resolveEffectiveTheme(
        appearance.ui.themeMode,
        mq?.matches ?? true,
      );
      const root = document.documentElement;
      root.dataset.theme = effective;
      for (const [name, value] of Object.entries(
        uiCssVariables(appearance.ui, effective),
      )) {
        if (value === null) root.style.removeProperty(name);
        else root.style.setProperty(name, value);
      }
      setEffectiveTheme(effective);
    };
    apply();
    mq?.addEventListener?.("change", apply);
    return () => mq?.removeEventListener?.("change", apply);
  }, [appearance.ui]);

  const update = useCallback(
    (next: AppearanceSettings) => {
      changedRef.current = true;
      const valid = normalizeAppearance(next);
      setAppearance(valid);
      system
        .saveAppearance(valid)
        .catch((err: unknown) => onErrorRef.current(err));
    },
    [system],
  );

  return { appearance, effectiveTheme, update };
}
