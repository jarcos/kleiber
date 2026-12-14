import { SHORTCUT_REFERENCE } from "../domain/shortcuts";

export function KeyboardShortcutsModal({ onClose }: { onClose: () => void }) {
  return (
    <div
      role="dialog"
      aria-label="Keyboard Shortcuts"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    >
      <div className="max-h-full w-full max-w-md overflow-y-auto rounded-[10px] border border-[var(--border-hover)] bg-[var(--bg-emblem)] p-5 shadow-2xl">
        <div className="flex items-center justify-between border-b border-[var(--border)] pb-3">
          <h2 className="text-ui-14 font-semibold text-[var(--ink-primary)]">
            Keyboard Shortcuts
          </h2>
          <button
            type="button"
            autoFocus
            onClick={onClose}
            className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-ui-11 text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
          >
            Esc
          </button>
        </div>
        <dl className="mt-2">
          {SHORTCUT_REFERENCE.map((entry) => (
            <div
              key={entry.keys}
              className="flex items-center justify-between gap-4 py-1.5 text-ui-12"
            >
              <dt className="text-[var(--ink-secondary)]">{entry.label}</dt>
              <dd className="kleiber-mono shrink-0 rounded-[4px] bg-[var(--bg-btn)] px-1.5 py-0.5 text-ui-11 text-[var(--ink-primary)]">
                {entry.keys}
              </dd>
            </div>
          ))}
        </dl>
      </div>
    </div>
  );
}
