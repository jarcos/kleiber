import { useState } from "react";
import type {
  ProjectListMetrics,
  SidebarScope,
} from "../domain/conductorStage";
import type { ProviderProfile } from "../domain/health";
import type { QuotaState } from "../domain/session";

interface SidebarProps {
  version: string | null;
  focused: ProjectListMetrics[];
  parked: ProjectListMetrics[];
  totalProjects: number;
  scope: SidebarScope;
  decisionCount: number;
  readyCount: number;
  pendingProposalCount: number;
  providers: ProviderProfile[];
  quotas: QuotaState[];
  onSelectScope: (scope: SidebarScope) => void;
  onOpenCommandPalette: () => void;
  onOpenRegisterProject: () => void;
  onResetQuota: (providerId: string) => void;
}

const DOT_COLOR: Record<ProjectListMetrics["dotTone"], string> = {
  amber: "bg-[#d29922]",
  blue: "bg-[#388bfd]",
  green: "bg-[#3fb950]",
  muted: "bg-[#62626b]",
};

export function Sidebar({
  version,
  focused,
  parked,
  totalProjects,
  scope,
  decisionCount,
  readyCount,
  pendingProposalCount,
  providers,
  quotas,
  onSelectScope,
  onOpenCommandPalette,
  onOpenRegisterProject,
  onResetQuota,
}: SidebarProps) {
  const [showParked, setShowParked] = useState(false);

  const isProjectActive = (id: string) =>
    scope.kind === "project" && scope.projectId === id;

  return (
    <aside className="flex h-full flex-col border-r border-[#2a2a2a] bg-[#161616] px-3 py-3.5 select-none overflow-hidden">
      <div className="flex items-center justify-between px-1.5 pb-3.5 pt-0.5">
        <div className="flex items-center gap-2.5">
          <div
            aria-hidden="true"
            className="flex h-6 w-6 items-center justify-center rounded-[5px] border border-[#2a2a2a] bg-[#1c1c1c]"
          >
            <svg width="13" height="13" viewBox="0 0 24 24" fill="#f5f5f5">
              <rect x="4" y="3" width="4.5" height="18" />
              <polygon points="10,12 17,3 21.5,3 14.5,12" />
              <polygon points="10,12 14.5,12 21.5,21 17,21" />
            </svg>
          </div>
          <div>
            <h1 className="text-[13.5px] font-semibold leading-none tracking-[-0.2px] text-[#f5f5f5]">
              Kleiber
            </h1>
            {version && (
              <p className="mt-0.5 text-[10px] text-[#707070]">
                v{version} · MIT
              </p>
            )}
          </div>
        </div>
        <button
          type="button"
          onClick={onOpenCommandPalette}
          title="Command Palette (⌘K)"
          className="kleiber-mono inline-flex items-center gap-1 rounded-[5px] border border-[#2a2a2a] bg-[#272727] px-2 py-0.5 text-[10.5px] text-[#929292] transition hover:border-[#3a3a3a] hover:text-[#f5f5f5]"
        >
          ⌘K
        </button>
      </div>

      <div className="flex-1 overflow-y-auto pr-0.5">
        <div className="mt-2">
          <div className="flex items-center justify-between px-2 pb-1.5 text-[10.5px] font-medium uppercase tracking-[0.4px] text-[#707070]">
            <span>Focus</span>
            <div className="flex items-center gap-1.5">
              <span className="kleiber-mono text-[10.5px]">
                {focused.length} / {totalProjects}
              </span>
              <button
                type="button"
                aria-label="Register project"
                title="Register project"
                onClick={onOpenRegisterProject}
                className="inline-flex h-4 w-4 items-center justify-center rounded text-[#929292] hover:bg-[#222222] hover:text-[#f5f5f5]"
              >
                +
              </button>
            </div>
          </div>

          <div className="flex flex-col gap-0.5">
            {focused.map((item) => {
              const active = isProjectActive(item.project.id);
              return (
                <button
                  key={item.project.id}
                  type="button"
                  onClick={() =>
                    onSelectScope({
                      kind: "project",
                      projectId: item.project.id,
                    })
                  }
                  className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-[12.5px] font-medium transition ${
                    active
                      ? "border-[#2a2a2a] bg-[#262626] text-[#f5f5f5]"
                      : "border-transparent text-[#e5e5e5] hover:bg-[#222222] hover:text-[#f5f5f5]"
                  }`}
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <span
                      className={`h-[7px] w-[7px] shrink-0 rounded-full ${DOT_COLOR[item.dotTone]}`}
                    />
                    <span className="truncate">{item.project.name}</span>
                  </span>
                  <span
                    className={`kleiber-mono text-[10.5px] ${
                      item.blockedCount > 0
                        ? "text-[#d29922]"
                        : "text-[#707070]"
                    }`}
                  >
                    {item.openCount}
                  </span>
                </button>
              );
            })}
          </div>

          {parked.length > 0 && (
            <div className="mt-1">
              <button
                type="button"
                onClick={() => setShowParked((prev) => !prev)}
                className="flex w-full items-center gap-1.5 rounded-[6px] px-2 py-1.5 text-[11.5px] text-[#707070] transition hover:bg-[#222222] hover:text-[#e5e5e5]"
              >
                <span className="text-[10px]">{showParked ? "▾" : "▸"}</span>
                <span>{parked.length} parked workspaces</span>
              </button>
              {showParked && (
                <div className="mt-0.5 flex flex-col gap-0.5 pl-2">
                  {parked.map((item) => {
                    const active = isProjectActive(item.project.id);
                    return (
                      <button
                        key={item.project.id}
                        type="button"
                        onClick={() =>
                          onSelectScope({
                            kind: "project",
                            projectId: item.project.id,
                          })
                        }
                        className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-1.5 text-left text-[12px] transition ${
                          active
                            ? "border-[#2a2a2a] bg-[#262626] text-[#f5f5f5]"
                            : "border-transparent text-[#929292] hover:bg-[#222222] hover:text-[#f5f5f5]"
                        }`}
                      >
                        <span className="flex min-w-0 items-center gap-2">
                          <span
                            className={`h-[6px] w-[6px] shrink-0 rounded-full ${DOT_COLOR[item.dotTone]}`}
                          />
                          <span className="truncate">{item.project.name}</span>
                        </span>
                        <span className="kleiber-mono text-[10px] text-[#707070]">
                          {item.openCount}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>

        <div className="mt-4">
          <div className="px-2 pb-1.5 text-[10.5px] font-medium uppercase tracking-[0.4px] text-[#707070]">
            Attention
          </div>
          <div className="flex flex-col gap-0.5">
            <button
              type="button"
              onClick={() => onSelectScope({ kind: "decisions" })}
              className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-[12.5px] font-medium transition ${
                scope.kind === "decisions"
                  ? "border-[#2a2a2a] bg-[#262626] text-[#f5f5f5]"
                  : "border-transparent text-[#e5e5e5] hover:bg-[#222222]"
              }`}
            >
              <span className="flex items-center gap-2">
                <span className="h-[7px] w-[7px] rounded-full bg-[#d29922]" />
                Decisions
              </span>
              <span className="kleiber-mono text-[10.5px] text-[#d29922]">
                {decisionCount}
              </span>
            </button>

            <button
              type="button"
              onClick={() => onSelectScope({ kind: "ready" })}
              className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-[12.5px] font-medium transition ${
                scope.kind === "ready"
                  ? "border-[#2a2a2a] bg-[#262626] text-[#f5f5f5]"
                  : "border-transparent text-[#e5e5e5] hover:bg-[#222222]"
              }`}
            >
              <span className="flex items-center gap-2">
                <span className="h-[7px] w-[7px] rounded-full bg-[#388bfd]" />
                Ready Queue
              </span>
              <span className="kleiber-mono text-[10.5px] text-[#707070]">
                {readyCount}
              </span>
            </button>

            <button
              type="button"
              onClick={() => onSelectScope({ kind: "insights" })}
              className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-[12.5px] font-medium transition ${
                scope.kind === "insights"
                  ? "border-[#2a2a2a] bg-[#262626] text-[#f5f5f5]"
                  : "border-transparent text-[#e5e5e5] hover:bg-[#222222]"
              }`}
            >
              <span className="flex items-center gap-2">
                <span className="h-[7px] w-[7px] rounded-full bg-[#a371f7]" />
                Orchestrator &amp; Insights
              </span>
              <span className="kleiber-mono text-[10.5px] text-[#707070]">
                {pendingProposalCount}
              </span>
            </button>
          </div>
        </div>
      </div>

      <div className="mt-auto border-t border-[#242424] pt-3.5">
        <div className="px-2 pb-1.5 text-[10.5px] font-medium uppercase tracking-[0.4px] text-[#707070]">
          Live Quotas
        </div>
        {providers.map((provider) => {
          const quota = quotas.find((q) => q.provider_id === provider.id);
          const pct = quota?.available_pct ?? provider.available_quota_pct;
          const barColor =
            pct <= 25
              ? "bg-[#d29922]"
              : provider.kind === "agy_cli"
                ? "bg-[#388bfd]"
                : "bg-[#3fb950]";
          return (
            <div
              key={provider.id}
              className="flex flex-col gap-1.5 px-2 py-1.5"
            >
              <div className="flex items-center justify-between gap-2 text-[11.5px]">
                <span className="truncate font-medium text-[#e5e5e5]">
                  {provider.display_name.split(" (")[0]}
                </span>
                <button
                  type="button"
                  aria-label={`Reset quota for ${provider.display_name}`}
                  title="Click to reset quota to 100%"
                  onClick={() => onResetQuota(provider.id)}
                  className={`kleiber-mono shrink-0 text-[10.5px] transition hover:underline ${
                    pct <= 25 ? "text-[#d29922]" : "text-[#707070]"
                  }`}
                >
                  {pct <= 25 ? `${pct}% · Failover` : `${pct}%`}
                </button>
              </div>
              <div className="h-[3px] overflow-hidden rounded-[2px] bg-[#272727]">
                <div
                  className={`h-full rounded-[2px] transition-all duration-300 ${barColor}`}
                  style={{ width: `${pct}%` }}
                />
              </div>
            </div>
          );
        })}
      </div>
    </aside>
  );
}
