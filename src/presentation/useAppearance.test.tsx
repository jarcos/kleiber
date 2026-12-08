import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_APPEARANCE } from "../domain/appearance";
import { useAppearance } from "./useAppearance";

const root = document.documentElement;

function port(stored: unknown = DEFAULT_APPEARANCE) {
  return {
    getAppearance: vi.fn().mockResolvedValue(stored),
    saveAppearance: vi.fn().mockImplementation(async (next) => next),
  };
}

afterEach(() => {
  root.removeAttribute("style");
  Reflect.deleteProperty(window, "matchMedia");
});

describe("useAppearance", () => {
  it("applies the persisted appearance on start", async () => {
    const system = port({
      ui: { themeMode: "light", fontSize: 15, fontFamily: "Avenir" },
    });
    const { result } = renderHook(() => useAppearance(system, vi.fn()));

    await waitFor(() => expect(result.current.effectiveTheme).toBe("light"));
    expect(root.dataset.theme).toBe("light");
    expect(root.style.getPropertyValue("--font-sans")).toContain("Avenir");
    expect(root.style.getPropertyValue("--ui-font-scale")).toBe(
      String(15 / 13),
    );
  });

  it("applies changes immediately, persists them, and can undo overrides", async () => {
    const system = port();
    const { result } = renderHook(() => useAppearance(system, vi.fn()));
    await waitFor(() => expect(system.getAppearance).toHaveBeenCalled());

    const next = {
      ...DEFAULT_APPEARANCE,
      ui: { ...DEFAULT_APPEARANCE.ui, accentColor: "#7c3aed" },
    };
    act(() => result.current.update(next));
    expect(root.style.getPropertyValue("--btn-primary-bg")).not.toBe("");
    expect(system.saveAppearance).toHaveBeenCalledWith(next);

    act(() => result.current.update(DEFAULT_APPEARANCE));
    expect(root.style.getPropertyValue("--btn-primary-bg")).toBe("");
  });

  it("follows the operating system in system mode", async () => {
    let listener = () => {};
    const media = {
      matches: false,
      addEventListener: (_: string, cb: () => void) => (listener = cb),
      removeEventListener: vi.fn(),
    };
    window.matchMedia = vi.fn(() => media as unknown as MediaQueryList);
    const system = port({ ui: { themeMode: "system" } });
    const { result, unmount } = renderHook(() =>
      useAppearance(system, vi.fn()),
    );

    await waitFor(() => expect(result.current.effectiveTheme).toBe("light"));
    act(() => {
      media.matches = true;
      listener();
    });
    expect(result.current.effectiveTheme).toBe("dark");
    unmount();
    expect(media.removeEventListener).toHaveBeenCalled();
  });

  it("keeps the defaults when loading fails and reports failed saves", async () => {
    const system = port();
    system.getAppearance.mockRejectedValue("unreadable");
    system.saveAppearance.mockRejectedValue("disk full");
    const onError = vi.fn();
    const { result } = renderHook(() => useAppearance(system, onError));

    await waitFor(() => expect(onError).toHaveBeenCalledWith("unreadable"));
    expect(result.current.appearance).toEqual(DEFAULT_APPEARANCE);
    act(() => result.current.update(DEFAULT_APPEARANCE));
    await waitFor(() => expect(onError).toHaveBeenCalledWith("disk full"));
  });

  it("does not let a slow load overwrite a newer change", async () => {
    const system = port();
    let resolve: (value: unknown) => void = () => {};
    system.getAppearance.mockReturnValue(new Promise((r) => (resolve = r)));
    const { result } = renderHook(() => useAppearance(system, vi.fn()));

    const next = {
      ...DEFAULT_APPEARANCE,
      ui: { ...DEFAULT_APPEARANCE.ui, fontSize: 16 },
    };
    act(() => result.current.update(next));
    await act(async () => resolve(DEFAULT_APPEARANCE));
    expect(result.current.appearance.ui.fontSize).toBe(16);
  });
});
