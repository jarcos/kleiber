import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { throttle } from "./throttle";

describe("throttle", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("runs the first call immediately", () => {
    const action = vi.fn();
    throttle(action, 100)();
    expect(action).toHaveBeenCalledTimes(1);
  });

  it("collapses a burst into one trailing run", () => {
    const action = vi.fn();
    const call = throttle(action, 100);
    for (let i = 0; i < 10; i += 1) call();
    expect(action).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(100);
    expect(action).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(1000);
    expect(action).toHaveBeenCalledTimes(2);
  });

  it("accepts a new leading call once the window passes quietly", () => {
    const action = vi.fn();
    const call = throttle(action, 100);
    call();
    vi.advanceTimersByTime(100);
    call();
    expect(action).toHaveBeenCalledTimes(2);
  });

  it("keeps spacing runs while calls continue", () => {
    const action = vi.fn();
    const call = throttle(action, 100);
    call();
    call();
    vi.advanceTimersByTime(100);
    call();
    expect(action).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(100);
    expect(action).toHaveBeenCalledTimes(3);
  });

  it("drops a pending run when cancelled", () => {
    const action = vi.fn();
    const call = throttle(action, 100);
    call();
    call();
    call.cancel();
    vi.advanceTimersByTime(500);
    expect(action).toHaveBeenCalledTimes(1);
    call.cancel();
  });
});
