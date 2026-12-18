import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_LAYOUT, toggleCollapsed } from "../domain/layout";
import { useLayout } from "./useLayout";

function port(stored: unknown = DEFAULT_LAYOUT) {
  return {
    getLayout: vi.fn().mockResolvedValue(stored),
    saveLayout: vi.fn().mockImplementation(async (next) => next),
  };
}

describe("useLayout", () => {
  it("loads the persisted layout, repairing corrupt values", async () => {
    const system = port({
      projectsSidebar: { collapsed: true, width: 99999 },
      agentsColumn: "junk",
    });
    const { result } = renderHook(() => useLayout(system, vi.fn()));
    await waitFor(() =>
      expect(result.current.layout.projectsSidebar.collapsed).toBe(true),
    );
    expect(result.current.layout.projectsSidebar.width).toBe(420);
    expect(result.current.layout.agentsColumn).toEqual(
      DEFAULT_LAYOUT.agentsColumn,
    );
  });

  it("previews without saving and persists on commit", async () => {
    const system = port();
    const { result } = renderHook(() => useLayout(system, vi.fn()));
    await waitFor(() => expect(system.getLayout).toHaveBeenCalled());

    act(() => result.current.preview("agentsColumn", 400));
    expect(result.current.layout.agentsColumn.width).toBe(400);
    expect(system.saveLayout).not.toHaveBeenCalled();

    act(() => result.current.commit());
    expect(system.saveLayout).toHaveBeenCalledWith(result.current.layout);
    expect(system.saveLayout).toHaveBeenCalledTimes(1);
  });

  it("applies and persists a discrete change in one step", async () => {
    const system = port();
    const { result } = renderHook(() => useLayout(system, vi.fn()));
    await waitFor(() => expect(system.getLayout).toHaveBeenCalled());

    act(() => result.current.change((l) => toggleCollapsed(l, "agentsColumn")));
    expect(result.current.layout.agentsColumn.collapsed).toBe(true);
    expect(system.saveLayout).toHaveBeenCalledWith(
      expect.objectContaining({
        agentsColumn: expect.objectContaining({ collapsed: true }),
      }),
    );
  });

  it("keeps a local change when the stored layout arrives late", async () => {
    let resolve: (value: unknown) => void = () => {};
    const system = {
      getLayout: vi.fn().mockReturnValue(new Promise((r) => (resolve = r))),
      saveLayout: vi.fn().mockImplementation(async (next) => next),
    };
    const { result } = renderHook(() => useLayout(system, vi.fn()));
    act(() => result.current.change((l) => toggleCollapsed(l, "agentsColumn")));
    await act(async () => resolve(DEFAULT_LAYOUT));
    expect(result.current.layout.agentsColumn.collapsed).toBe(true);
  });

  it("reports load and save failures", async () => {
    const onError = vi.fn();
    const system = {
      getLayout: vi.fn().mockRejectedValue(new Error("read")),
      saveLayout: vi.fn().mockRejectedValue(new Error("write")),
    };
    const { result } = renderHook(() => useLayout(system, onError));
    await waitFor(() => expect(onError).toHaveBeenCalledTimes(1));
    act(() => result.current.change((l) => toggleCollapsed(l, "agentsColumn")));
    await waitFor(() => expect(onError).toHaveBeenCalledTimes(2));
    expect(result.current.layout.agentsColumn.collapsed).toBe(true);
  });
});
