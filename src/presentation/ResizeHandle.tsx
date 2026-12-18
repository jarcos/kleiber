import { useEffect, useRef, useState, type KeyboardEvent } from "react";

const KEY_STEP = 16;
const KEY_STEP_LARGE = 64;

interface ResizeHandleProps {
  label: string;
  value: number;
  min: number;
  max: number;
  /** Which side of its panel the handle sits on; `end` grows the panel rightwards. */
  edge?: "start" | "end";
  onResize: (width: number) => void;
  onCommit: () => void;
  onReset: () => void;
}

/** Draggable, keyboard-accessible column divider. */
export function ResizeHandle({
  label,
  value,
  min,
  max,
  edge = "end",
  onResize,
  onCommit,
  onReset,
}: ResizeHandleProps) {
  const [dragging, setDragging] = useState(false);
  const origin = useRef({ x: 0, width: 0 });
  const callbacks = useRef({ onResize, onCommit });
  callbacks.current = { onResize, onCommit };
  const sign = edge === "end" ? 1 : -1;

  useEffect(() => {
    if (!dragging) return;
    const move = (event: MouseEvent) => {
      callbacks.current.onResize(
        origin.current.width + sign * (event.clientX - origin.current.x),
      );
    };
    const stop = () => {
      setDragging(false);
      callbacks.current.onCommit();
    };
    window.addEventListener("mousemove", move, true);
    window.addEventListener("mouseup", stop, true);
    const { cursor, userSelect } = document.body.style;
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";
    return () => {
      window.removeEventListener("mousemove", move, true);
      window.removeEventListener("mouseup", stop, true);
      document.body.style.cursor = cursor;
      document.body.style.userSelect = userSelect;
    };
  }, [dragging, sign]);

  function onKeyDown(event: KeyboardEvent) {
    const step = event.shiftKey ? KEY_STEP_LARGE : KEY_STEP;
    let next: number;
    if (event.key === "ArrowRight") next = value + sign * step;
    else if (event.key === "ArrowLeft") next = value - sign * step;
    else if (event.key === "Home") next = min;
    else if (event.key === "End") next = max;
    else return;
    event.preventDefault();
    onResize(next);
    onCommit();
  }

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={value}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      title="Drag to resize, double-click to reset"
      data-dragging={dragging || undefined}
      onMouseDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        origin.current = { x: event.clientX, width: value };
        setDragging(true);
      }}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
      className={`kleiber-resize-handle ${
        edge === "end" ? "kleiber-resize-handle-end" : "kleiber-resize-handle-start"
      }`}
    />
  );
}
