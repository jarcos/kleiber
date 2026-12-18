// Leading + trailing throttle: the first call runs at once, calls inside the
// window collapse into one trailing run, so the last state is never dropped.

export interface Throttled {
  (): void;
  cancel(): void;
}

export function throttle(action: () => void, intervalMs: number): Throttled {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let pending = false;

  const open = () => {
    timer = setTimeout(() => {
      timer = null;
      if (pending) {
        pending = false;
        action();
        open();
      }
    }, intervalMs);
  };

  const throttled = (() => {
    if (timer !== null) {
      pending = true;
      return;
    }
    action();
    open();
  }) as Throttled;

  throttled.cancel = () => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
    pending = false;
  };
  return throttled;
}
