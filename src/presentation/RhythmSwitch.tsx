import type { ExecutionMode } from "../domain/session";

const MODES: { mode: ExecutionMode; label: string }[] = [
  { mode: "conductor", label: "Conductor" },
  { mode: "orchestrator", label: "Orchestrator" },
];

/** Chooses how the next agent session runs: live terminal or one unattended run. */
export function RhythmSwitch({
  rhythm,
  onChange,
}: {
  rhythm: ExecutionMode;
  onChange: (mode: ExecutionMode) => void;
}) {
  return (
    <div
      role="group"
      aria-label="Execution Rhythm"
      className="inline-flex shrink-0 rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-0.5"
    >
      {MODES.map(({ mode, label }) => (
        <button
          key={mode}
          type="button"
          aria-pressed={rhythm === mode}
          onClick={() => onChange(mode)}
          className={`rounded-[3px] px-2 py-[3px] text-ui-11 font-medium transition ${
            rhythm === mode
              ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
              : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
          }`}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
