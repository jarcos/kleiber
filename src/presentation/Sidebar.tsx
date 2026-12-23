import { useState } from "react";
import type {
  ProjectListMetrics,
  SidebarScope,
} from "../domain/conductorStage";
import type { GodModeIndicator } from "../domain/godMode";
import type { ProviderProfile } from "../domain/health";
import { formatResetCountdown, type QuotaState } from "../domain/session";
import type { ProviderReadiness, UpdateInfo } from "../domain/settings";
import { ProjectsRail } from "./ProjectsRail";
import { Spinner, type BusyActionKey } from "./Spinner";

interface SidebarProps {
  version: string | null;
  focused: ProjectListMetrics[];
  parked: ProjectListMetrics[];
  totalProjects: number;
  scope: SidebarScope;
  decisionCount: number;
  readyCount: number;
  pendingProposalCount: number;
  godMode: GodModeIndicator;
  godModeWaitingCount: number;
  providers: ProviderProfile[];
  quotas: QuotaState[];
  readiness: ProviderReadiness[];
  updateInfo: UpdateInfo | null;
  installingUpdate: boolean;
  busyKey: BusyActionKey | null;
  collapsed: boolean;
  onToggleCollapsed: () => void;
  onSelectScope: (scope: SidebarScope) => void;
  onOpenCommandPalette: () => void;
  onOpenRegisterProject: () => void;
  onOpenSettings: () => void;
  onInstallUpdate: () => void;
  onSyncQuotas: () => void;
  onResetQuota: (providerId: string) => void;
}

const GOD_MODE_TONE: Record<GodModeIndicator["tone"], string> = {
  off: "text-[var(--ink-muted)]",
  running: "text-[var(--green)]",
  paused: "text-[var(--amber)]",
};

const DOT_COLOR: Record<ProjectListMetrics["dotTone"], string> = {
  amber: "bg-[var(--amber)]",
  blue: "bg-[var(--blue)]",
  green: "bg-[var(--green)]",
  muted: "bg-[var(--ink-ghost)]",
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
  godMode,
  godModeWaitingCount,
  providers,
  quotas,
  readiness,
  updateInfo,
  installingUpdate,
  busyKey,
  collapsed,
  onToggleCollapsed,
  onSelectScope,
  onOpenCommandPalette,
  onOpenRegisterProject,
  onOpenSettings,
  onInstallUpdate,
  onSyncQuotas,
  onResetQuota,
}: SidebarProps) {
  const [showParked, setShowParked] = useState(false);

  const isProjectActive = (id: string) =>
    scope.kind === "project" && scope.projectId === id;

  if (collapsed) {
    return (
      <ProjectsRail
        projects={[...focused, ...parked]}
        scope={scope}
        onSelectScope={onSelectScope}
        onExpand={onToggleCollapsed}
        onOpenCommandPalette={onOpenCommandPalette}
        onOpenRegisterProject={onOpenRegisterProject}
        onOpenSettings={onOpenSettings}
      />
    );
  }

  return (
    <aside className="flex h-full min-h-0 flex-col border-r border-[var(--border)] bg-[var(--bg-sidebar)] px-3 py-3.5 select-none overflow-hidden">
      <div className="flex items-center justify-between px-1.5 pb-3.5 pt-0.5">
        <div className="flex items-center gap-2.5">
          <div
            aria-hidden="true"
            className="flex h-6 w-6 items-center justify-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-emblem)] text-[var(--ink-primary)]"
          >
            <svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor">
              <rect x="4" y="3" width="4.5" height="18" />
              <polygon points="10,12 17,3 21.5,3 14.5,12" />
              <polygon points="10,12 14.5,12 21.5,21 17,21" />
            </svg>
          </div>
          <div>
            <h1 className="text-ui-13h font-semibold leading-none tracking-[-0.2px] text-[var(--ink-primary)]">
              Kleiber
            </h1>
            {version && (
              <p className="mt-0.5 text-ui-10 text-[var(--ink-muted)]">
                v{version} · MIT
              </p>
            )}
          </div>
        </div>
        <div className="flex items-center gap-1.5">
        <button
          type="button"
          data-testid="god-mode-indicator"
          onClick={() => onSelectScope({ kind: "god_mode" })}
          title={godMode.detail}
          className={`kleiber-mono inline-flex items-center gap-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h transition hover:border-[var(--border-hover)] ${GOD_MODE_TONE[godMode.tone]}`}
        >
          <span aria-hidden="true">●</span>
          {godMode.label}
        </button>
        <button
          type="button"
          onClick={onOpenCommandPalette}
          title="Command Palette (⌘K)"
          className="kleiber-mono inline-flex items-center gap-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-body)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
        >
          ⌘K
        </button>
        <button
          type="button"
          aria-label="Collapse projects sidebar"
          title="Collapse projects sidebar"
          onClick={onToggleCollapsed}
          className="kleiber-mono inline-flex items-center rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10h text-[var(--ink-body)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
        >
          «
        </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto pr-0.5">
        <div className="mt-2">
          <div className="flex items-center justify-between px-2 pb-1.5 text-ui-10h font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
            <span>Focus</span>
            <div className="flex items-center gap-1.5">
              <span className="kleiber-mono text-ui-10h">
                {focused.length} / {totalProjects}
              </span>
              <button
                type="button"
                aria-label="New project / workspace"
                title="New project / workspace"
                onClick={onOpenRegisterProject}
                className="inline-flex h-4 w-4 items-center justify-center rounded text-[var(--ink-body)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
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
                  className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-ui-12h font-medium transition ${
                    active
                      ? "border-[var(--border)] bg-[var(--bg-active-sidebar)] text-[var(--ink-primary)]"
                      : "border-transparent text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
                  }`}
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <span
                      className={`h-[7px] w-[7px] shrink-0 rounded-full ${DOT_COLOR[item.dotTone]}`}
                    />
                    <span className="truncate">{item.project.name}</span>
                  </span>
                  <span
                    className={`kleiber-mono text-ui-10h ${
                      item.blockedCount > 0
                        ? "text-[var(--amber)]"
                        : "text-[var(--ink-muted)]"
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
                className="flex w-full items-center gap-1.5 rounded-[6px] px-2 py-1.5 text-ui-11h text-[var(--ink-muted)] transition hover:bg-[var(--bg-hover)] hover:text-[var(--ink-secondary)]"
              >
                <span className="text-ui-10">{showParked ? "▾" : "▸"}</span>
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
                        className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-1.5 text-left text-ui-12 transition ${
                          active
                            ? "border-[var(--border)] bg-[var(--bg-active-sidebar)] text-[var(--ink-primary)]"
                            : "border-transparent text-[var(--ink-body)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
                        }`}
                      >
                        <span className="flex min-w-0 items-center gap-2">
                          <span
                            className={`h-[6px] w-[6px] shrink-0 rounded-full ${DOT_COLOR[item.dotTone]}`}
                          />
                          <span className="truncate">{item.project.name}</span>
                        </span>
                        <span className="kleiber-mono text-ui-10 text-[var(--ink-muted)]">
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
          <div className="px-2 pb-1.5 text-ui-10h font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
            Attention
          </div>
          <div className="flex flex-col gap-0.5">
            <button
              type="button"
              onClick={() => onSelectScope({ kind: "decisions" })}
              className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-ui-12h font-medium transition ${
                scope.kind === "decisions"
                  ? "border-[var(--border)] bg-[var(--bg-active-sidebar)] text-[var(--ink-primary)]"
                  : "border-transparent text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <span className="flex items-center gap-2">
                <span className="h-[7px] w-[7px] rounded-full bg-[var(--amber)]" />
                Inbox
              </span>
              <span
                title="Unified Inbox: every decision, failed .gate, and subagent question across projects"
                className="kleiber-mono text-ui-10h text-[var(--amber)]"
              >
                {decisionCount}
              </span>
            </button>

            <button
              type="button"
              onClick={() => onSelectScope({ kind: "ready" })}
              className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-ui-12h font-medium transition ${
                scope.kind === "ready"
                  ? "border-[var(--border)] bg-[var(--bg-active-sidebar)] text-[var(--ink-primary)]"
                  : "border-transparent text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <span className="flex items-center gap-2">
                <span className="h-[7px] w-[7px] rounded-full bg-[var(--blue)]" />
                Ready Queue
              </span>
              <span className="kleiber-mono text-ui-10h text-[var(--ink-muted)]">
                {readyCount}
              </span>
            </button>

            <button
              type="button"
              onClick={() => onSelectScope({ kind: "insights" })}
              className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-ui-12h font-medium transition ${
                scope.kind === "insights"
                  ? "border-[var(--border)] bg-[var(--bg-active-sidebar)] text-[var(--ink-primary)]"
                  : "border-transparent text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <span className="flex items-center gap-2">
                <span className="h-[7px] w-[7px] rounded-full bg-[var(--purple)]" />
                Orchestrator &amp; Insights
              </span>
              <span className="kleiber-mono text-ui-10h text-[var(--ink-muted)]">
                {pendingProposalCount}
              </span>
            </button>

            <button
              type="button"
              onClick={() => onSelectScope({ kind: "god_mode" })}
              className={`flex w-full items-center justify-between rounded-[6px] border px-2 py-[7px] text-left text-ui-12h font-medium transition ${
                scope.kind === "god_mode"
                  ? "border-[var(--border)] bg-[var(--bg-active-sidebar)] text-[var(--ink-primary)]"
                  : "border-transparent text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <span className="flex items-center gap-2">
                <span className="h-[7px] w-[7px] rounded-full bg-[var(--green)]" />
                Autopilot
              </span>
              <span
                title="Open Autopilot (God Mode) input requests waiting for your answer"
                className="kleiber-mono text-ui-10h text-[var(--amber)]"
              >
                {godModeWaitingCount}
              </span>
            </button>
          </div>
        </div>
      </div>

      <div className="mt-auto border-t border-[var(--border-subtle)] pt-3">
        <div className="flex items-center justify-between px-2 pb-1 text-ui-10h font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
          <span>Live Quotas</span>
          <button
            type="button"
            disabled={busyKey !== null}
            aria-label="Sync live quotas"
            title="Fetch live quotas from connected CLIs"
            onClick={onSyncQuotas}
            className="kleiber-mono inline-flex items-center gap-1 text-ui-10 normal-case text-[var(--ink-muted)] transition hover:text-[var(--ink-primary)] disabled:cursor-not-allowed disabled:opacity-50"
          >
            {busyKey === "sync_quotas" ? (
              <>
                <Spinner />
                Syncing...
              </>
            ) : (
              "↻ Sync"
            )}
          </button>
        </div>
        {providers
          .filter((p) => p.enabled)
          .map((provider) => {
            const quota = quotas.find((q) => q.provider_id === provider.id);
            const auth = readiness.find((r) => r.provider_id === provider.id);
            const needsAttention =
              auth &&
              (auth.state === "sign_in_required" ||
                auth.state === "cli_not_found");
            const nowUnix = Math.floor(Date.now() / 1000);
            const pct5h = quota?.window_5h_pct ?? provider.available_quota_pct;
            const pctWeekly = quota?.weekly_pct ?? provider.available_quota_pct;
            const reset5h = formatResetCountdown(
              quota?.window_5h_reset_unix ?? 0,
              nowUnix,
            );
            const resetWeekly = formatResetCountdown(
              quota?.weekly_reset_unix ?? 0,
              nowUnix,
            );
            const bar5hColor =
              pct5h <= 25
                ? "bg-[var(--amber)]"
                : provider.kind === "agy_cli"
                  ? "bg-[var(--blue)]"
                  : "bg-[var(--green)]";
            const barWeeklyColor =
              pctWeekly <= 25 ? "bg-[var(--amber)]" : "bg-[var(--purple)]";
            const isLow = pct5h <= 25 || pctWeekly <= 25;
            return (
              <div
                key={provider.id}
                className="flex flex-col gap-1.5 px-2 py-1.5"
              >
                <div className="flex items-center justify-between gap-2 text-ui-11h">
                  <span className="flex min-w-0 items-center gap-1.5">
                    <span className="truncate font-medium text-[var(--ink-secondary)]">
                      {provider.display_name.split(" (")[0]}
                    </span>
                    {needsAttention && (
                      <button
                        type="button"
                        onClick={onOpenSettings}
                        title={auth.detail}
                        className="kleiber-mono shrink-0 rounded-[4px] border border-[var(--amber)]/40 bg-[var(--bg-btn)] px-1.5 py-0 text-ui-9h text-[var(--amber)] hover:border-[var(--amber)]"
                      >
                        {auth.state === "cli_not_found"
                          ? "No CLI"
                          : "Sign in"}
                      </button>
                    )}
                  </span>
                  <button
                    type="button"
                    aria-label={`Reset quota for ${provider.display_name}`}
                    title="Reset both 5h and weekly quotas to 100%"
                    onClick={() => onResetQuota(provider.id)}
                    className={`kleiber-mono shrink-0 text-ui-10 transition hover:underline ${
                      isLow
                        ? "text-[var(--amber)]"
                        : "text-[var(--ink-ghost)] hover:text-[var(--ink-secondary)]"
                    }`}
                  >
                    {isLow ? "Failover · Reset" : "Reset"}
                  </button>
                </div>

                <div className="space-y-1">
                  <div className="flex items-center justify-between text-ui-10">
                    <span className="kleiber-mono text-[var(--ink-muted)]">
                      5h{reset5h ? ` · ${reset5h}` : ""}
                    </span>
                    <span
                      className={`kleiber-mono ${
                        pct5h <= 25
                          ? "text-[var(--amber)]"
                          : "text-[var(--ink-body)]"
                      }`}
                    >
                      {pct5h}% left
                    </span>
                  </div>
                  <div className="h-[3px] overflow-hidden rounded-[2px] bg-[var(--bg-btn)]">
                    <div
                      className={`h-full rounded-[2px] transition-all duration-300 ${bar5hColor}`}
                      style={{ width: `${pct5h}%` }}
                    />
                  </div>
                </div>

                <div className="space-y-1">
                  <div className="flex items-center justify-between text-ui-10">
                    <span className="kleiber-mono text-[var(--ink-muted)]">
                      Weekly{resetWeekly ? ` · ${resetWeekly}` : ""}
                    </span>
                    <span
                      className={`kleiber-mono ${
                        pctWeekly <= 25
                          ? "text-[var(--amber)]"
                          : "text-[var(--ink-body)]"
                      }`}
                    >
                      {pctWeekly}% left
                    </span>
                  </div>
                  <div className="h-[3px] overflow-hidden rounded-[2px] bg-[var(--bg-btn)]">
                    <div
                      className={`h-full rounded-[2px] transition-all duration-300 ${barWeeklyColor}`}
                      style={{ width: `${pctWeekly}%` }}
                    />
                  </div>
                </div>
              </div>
            );
          })}

        {updateInfo?.available && updateInfo.latest_version && (
          <button
            type="button"
            disabled={installingUpdate || busyKey !== null}
            onClick={onInstallUpdate}
            className="mt-2 flex w-full items-center justify-between rounded-[6px] border border-[var(--blue)]/50 bg-[var(--bg-btn)] px-2.5 py-1.5 text-ui-11h font-medium text-[var(--blue)] transition hover:border-[var(--blue)] disabled:cursor-not-allowed disabled:opacity-50"
          >
            <span className="inline-flex items-center gap-1.5">
              {installingUpdate && <Spinner />}
              {installingUpdate
                ? "Updating..."
                : `Update to v${updateInfo.latest_version}`}
            </span>
            <span className="kleiber-mono text-ui-10">↻</span>
          </button>
        )}

        <button
          type="button"
          onClick={onOpenSettings}
          className="mt-2 flex w-full items-center justify-between rounded-[6px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1.5 text-ui-12 font-medium text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
        >
          <span>Settings &amp; Subscriptions</span>
          <span className="kleiber-mono text-ui-10 text-[var(--ink-muted)]">
            ⌘,
          </span>
        </button>
      </div>
    </aside>
  );
}
