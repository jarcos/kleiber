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
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/75 px-4 pt-20"
    >
      <div className="w-full max-w-xl rounded-2xl border border-stone-700 bg-stone-950 p-4 shadow-2xl">
        <div className="flex items-center gap-2 border-b border-stone-800 pb-3">
          <input
            type="text"
            autoFocus
            aria-label="Command Palette search"
            placeholder="Jump to view, project, task, or session..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
            }}
            className="flex-1 bg-transparent text-sm text-stone-100 placeholder-stone-500 focus:outline-none"
          />
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-stone-800 px-2 py-1 text-[11px] text-stone-300 hover:bg-stone-700"
          >
            Esc
          </button>
        </div>

        <div className="mt-3 max-h-80 space-y-1 overflow-y-auto">
          {visible.length === 0 ? (
            <p className="py-6 text-center text-xs text-stone-500">
              No matching views, projects, tasks, or sessions.
            </p>
          ) : (
            visible.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => onSelect(item)}
                className="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2 text-left transition hover:bg-stone-900"
              >
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium text-stone-100">
                    {item.title}
                  </p>
                  <p className="truncate text-xs text-stone-500">
                    {item.subtitle}
                  </p>
                </div>
                <span className="shrink-0 rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] text-amber-300">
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
