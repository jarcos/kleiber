import { useState } from "react";
import {
  filterPaletteItems,
  type PaletteItem,
} from "../domain/commandPalette";

interface CommandPaletteProps {
  items: PaletteItem[];
  onSelect: (item: PaletteItem) => void;
  onClose: () => void;
}

export function CommandPalette({
  items,
  onSelect,
  onClose,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const visible = filterPaletteItems(items, query);

  return (
    <div
      role="dialog"
      aria-label="Command Palette"
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/55 px-4 pt-28"
    >
      <div className="w-[520px] max-w-[92vw] overflow-hidden rounded-[10px] border border-[var(--border-hover)] bg-[var(--bg-emblem)] shadow-[0_24px_64px_rgba(0,0,0,0.45)]">
        <div className="flex items-center border-b border-[var(--border)] pr-3">
          <input
            type="text"
            autoFocus
            aria-label="Command Palette search"
            placeholder="Jump to workspace, task, settings, or session..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
            }}
            className="flex-1 bg-transparent px-4 py-3.5 text-[14px] text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:outline-none"
          />
          <button
            type="button"
            onClick={onClose}
            className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
          >
            Esc
          </button>
        </div>

        <div className="max-h-80 space-y-0.5 overflow-y-auto p-2">
          {visible.length === 0 ? (
            <p className="py-6 text-center text-[12px] text-[var(--ink-muted)]">
              No matching workspaces, tasks, or sessions.
            </p>
          ) : (
            visible.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => onSelect(item)}
                className="flex w-full items-center justify-between gap-3 rounded-[6px] px-2.5 py-2 text-left text-[12.5px] text-[var(--ink-secondary)] transition hover:bg-[var(--bg-active-sidebar)] hover:text-[var(--ink-primary)]"
              >
                <div className="min-w-0">
                  <p className="truncate font-medium">{item.title}</p>
                  <p className="truncate text-[11px] text-[var(--ink-muted)]">
                    {item.subtitle}
                  </p>
                </div>
                <span className="kleiber-mono shrink-0 text-[10.5px] text-[var(--ink-muted)]">
                  {item.badge}
                </span>
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
