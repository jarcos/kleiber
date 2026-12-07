import { effortLabel, type ProviderProfile } from "../domain/health";
import {
  executionModeLabel,
  type ExecutionMode,
  type LaunchPlan,
} from "../domain/session";

interface LaunchModalProps {
  plan: LaunchPlan;
  providers: ProviderProfile[];
  mode: ExecutionMode;
  providerOverride: string;
  capabilitiesText: string;
  launching: boolean;
  onChangeMode: (mode: ExecutionMode) => void;
  onChangeProviderOverride: (providerId: string) => void;
  onChangeCapabilities: (value: string) => void;
  onConfirmLaunch: () => Promise<void>;
  onClose: () => void;
}

export function LaunchModal({
  plan,
  providers,
  mode,
  providerOverride,
  capabilitiesText,
  launching,
  onChangeMode,
  onChangeProviderOverride,
  onChangeCapabilities,
  onConfirmLaunch,
  onClose,
}: LaunchModalProps) {
  return (
    <div
      role="dialog"
      aria-label="Smart Task Launcher"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="max-h-[90vh] w-full max-w-2xl overflow-y-auto rounded-2xl border border-stone-700 bg-stone-900 p-6 shadow-2xl">
        <header className="flex items-start justify-between gap-4 border-b border-stone-800 pb-4">
          <div>
            <p className="text-xs uppercase tracking-wider text-amber-400">
              Smart Task Launcher · Fresh Context (0 history)
            </p>
            <h2 className="mt-1 text-lg font-semibold text-stone-100">
              {plan.task_title}
            </h2>
            <p className="text-xs text-stone-400">
              {plan.project_name} · {plan.working_dir}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-stone-800 px-2.5 py-1 text-xs text-stone-300 hover:bg-stone-700"
          >
            Close
          </button>
        </header>

        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          <label className="block text-xs text-stone-400">
            Execution mode
            <select
              aria-label="Execution mode"
              value={mode}
              onChange={(e) => onChangeMode(e.target.value as ExecutionMode)}
              className="mt-1 w-full rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
            >
              <option value="conductor">{executionModeLabel("conductor")}</option>
              <option value="orchestrator">
                {executionModeLabel("orchestrator")}
              </option>
            </select>
          </label>

          <label className="block text-xs text-stone-400">
            Provider override
            <select
              aria-label="Provider override"
              value={providerOverride}
              onChange={(e) => onChangeProviderOverride(e.target.value)}
              className="mt-1 w-full rounded-lg border border-stone-700 bg-stone-950 px-2.5 py-1.5 text-xs text-stone-100"
            >
              <option value="">Auto-balance by quota</option>
              {providers
                .filter((p) => p.enabled)
                .map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.display_name}
                  </option>
                ))}
            </select>
          </label>
        </div>

        <label className="mt-3 block text-xs text-stone-400">
          Required MCP capabilities (comma-separated; leave empty for 0 MCPs)
          <input
            type="text"
            placeholder="e.g. design, browser"
            value={capabilitiesText}
            onChange={(e) => onChangeCapabilities(e.target.value)}
            className="mt-1 w-full rounded-lg border border-stone-700 bg-stone-950 px-3 py-1.5 text-xs text-stone-100"
          />
        </label>

        <section className="mt-4 rounded-xl border border-stone-800 bg-stone-950/70 p-4 text-xs space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-medium text-amber-200">
              {plan.recommendation.provider_name} ·{" "}
              <code>{plan.recommendation.model}</code> (
              {effortLabel(plan.recommendation.effort)})
            </span>
            <div className="flex flex-wrap gap-1.5">
              <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-[11px] text-emerald-300">
                MCPs: {plan.mcp_selection.selected_servers.length} (saved ~
                {plan.mcp_selection.estimated_tokens_saved.toLocaleString()}{" "}
                tokens)
              </span>
              {plan.rtk_enabled && (
                <span className="rounded-full bg-sky-500/15 px-2.5 py-0.5 text-[11px] text-sky-300">
                  rtk active
                </span>
              )}
            </div>
          </div>
          <p className="text-stone-400">{plan.recommendation.reason}</p>
          <p className="font-mono text-[11px] text-stone-500 break-all">
            $ {plan.command_preview}
          </p>
        </section>

        <section className="mt-4">
          <div className="flex items-center justify-between text-xs text-stone-400">
            <span>Fresh Context Pack (~{plan.context_pack.estimated_tokens} tokens)</span>
            <span>MEMORY.md: {plan.context_pack.l0_memory_lines} lines</span>
          </div>
          <pre className="mt-1.5 max-h-44 overflow-y-auto rounded-xl border border-stone-800 bg-stone-950 p-3 font-mono text-[11px] text-stone-300 whitespace-pre-wrap">
            {plan.context_pack.prompt_markdown}
          </pre>
        </section>

        <footer className="mt-5 flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-stone-800 px-3 py-1.5 text-xs text-stone-300 hover:bg-stone-700"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={launching}
            onClick={onConfirmLaunch}
            className="rounded-lg bg-amber-500 px-4 py-1.5 text-xs font-semibold text-stone-950 hover:bg-amber-400 disabled:opacity-50"
          >
            {launching ? "Launching..." : "Launch Session"}
          </button>
        </footer>
      </div>
    </div>
  );
}
