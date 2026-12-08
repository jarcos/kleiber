import { useCallback, useState, type FormEvent } from "react";
import type { FileDropEvent } from "../domain/terminalDrop";
import type { ProviderKind } from "../domain/health";
import type { QuotaState } from "../domain/session";
import {
  createProviderFromPreset,
  PROVIDER_PRESETS,
  readinessLabel,
  type AppSettings,
  type PreferredTerminal,
  type ProviderReadiness,
  type ThemeMode,
  type UpdateInfo,
} from "../domain/settings";
import { EmbeddedTerminal } from "./EmbeddedTerminal";

interface SettingsModalProps {
  settings: AppSettings;
  quotas: QuotaState[];
  readiness: ProviderReadiness[];
  updateInfo: UpdateInfo | null;
  installingUpdate: boolean;
  effectiveTheme: "dark" | "light";
  onSave: (next: AppSettings) => Promise<void>;
  onCalibrateQuota: (
    providerId: string,
    window5hPct: number,
    weeklyPct: number,
  ) => Promise<void>;
  onRecheckReadiness: () => Promise<void>;
  onCheckUpdate: () => Promise<void>;
  onInstallUpdate: () => Promise<void>;
  onPtyAttachSignin: (
    providerId: string,
    cols: number,
    rows: number,
  ) => Promise<string>;
  onPtyWrite: (sessionKey: string, data: string) => Promise<void>;
  onPtyResize: (
    sessionKey: string,
    cols: number,
    rows: number,
  ) => Promise<void>;
  onPtyDetach: (sessionKey: string) => Promise<void>;
  onOpenUrl: (url: string) => Promise<void>;
  onPtySubscribeData: (
    handler: (session: string, data: string) => void,
  ) => Promise<() => void>;
  onPtySubscribeExit: (
    handler: (session: string) => void,
  ) => Promise<() => void>;
  onSubscribeFileDrop: (
    handler: (event: FileDropEvent) => void,
  ) => Promise<() => void>;
  onClose: () => void;
}

const THEMES: { id: ThemeMode; label: string }[] = [
  { id: "dark", label: "Dark" },
  { id: "light", label: "Light" },
  { id: "system", label: "System" },
];

export function SettingsModal({
  settings,
  quotas,
  readiness,
  updateInfo,
  installingUpdate,
  effectiveTheme,
  onSave,
  onCalibrateQuota,
  onRecheckReadiness,
  onCheckUpdate,
  onInstallUpdate,
  onPtyAttachSignin,
  onPtyWrite,
  onPtyResize,
  onPtyDetach,
  onOpenUrl,
  onPtySubscribeData,
  onPtySubscribeExit,
  onSubscribeFileDrop,
  onClose,
}: SettingsModalProps) {
  const [signinProviderId, setSigninProviderId] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);

  const attachSignin = useCallback(
    async (_sessionKey: string, cols: number, rows: number) => {
      if (!signinProviderId) return;
      await onPtyAttachSignin(signinProviderId, cols, rows);
    },
    [onPtyAttachSignin, signinProviderId],
  );

  async function handleRecheck() {
    setChecking(true);
    try {
      await onRecheckReadiness();
    } finally {
      setChecking(false);
    }
  }
  const [draft, setDraft] = useState<AppSettings>(() => ({
    ...settings,
    providers: settings.providers.map((p) => ({ ...p, models: { ...p.models } })),
    providerRuntime: settings.providerRuntime.map((r) => ({ ...r })),
  }));
  const [quotaDrafts, setQuotaDrafts] = useState<
    Record<string, { w5h: number; weekly: number }>
  >(() => {
    const initial: Record<string, { w5h: number; weekly: number }> = {};
    for (const p of settings.providers) {
      const q = quotas.find((item) => item.provider_id === p.id);
      initial[p.id] = {
        w5h: q?.window_5h_pct ?? p.available_quota_pct,
        weekly: q?.weekly_pct ?? p.available_quota_pct,
      };
    }
    return initial;
  });
  const [showAddProvider, setShowAddProvider] = useState(false);
  const [newKind, setNewKind] = useState<ProviderKind>("codex_cli");
  const [newName, setNewName] = useState("Codex CLI (ChatGPT)");
  const [newBinary, setNewBinary] = useState("codex");
  const [newConfigDir, setNewConfigDir] = useState("");

  function handlePresetChange(kind: ProviderKind) {
    setNewKind(kind);
    const preset = PROVIDER_PRESETS.find((p) => p.kind === kind);
    if (preset) {
      setNewName(preset.label);
      setNewBinary(preset.defaultBinary);
      setNewConfigDir(preset.defaultConfigDir ?? "");
    }
  }

  function handleAddProvider() {
    const { profile, runtime } = createProviderFromPreset(
      newKind,
      newName,
      newBinary,
      newConfigDir,
    );
    setDraft((prev) => ({
      ...prev,
      providers: [...prev.providers, profile],
      providerRuntime: [...prev.providerRuntime, runtime],
    }));
    setShowAddProvider(false);
  }

  function toggleProvider(providerId: string) {
    setDraft((prev) => ({
      ...prev,
      providers: prev.providers.map((p) =>
        p.id === providerId ? { ...p, enabled: !p.enabled } : p,
      ),
    }));
  }

  function removeProvider(providerId: string) {
    if (draft.providers.length <= 1) return;
    setDraft((prev) => ({
      ...prev,
      providers: prev.providers.filter((p) => p.id !== providerId),
      providerRuntime: prev.providerRuntime.filter(
        (r) => r.provider_id !== providerId,
      ),
    }));
  }

  function updateRuntime(
    providerId: string,
    field: "binary" | "config_dir",
    value: string,
  ) {
    setDraft((prev) => {
      const exists = prev.providerRuntime.some(
        (r) => r.provider_id === providerId,
      );
      const clean = value.trim() || null;
      const nextRuntime = exists
        ? prev.providerRuntime.map((r) =>
            r.provider_id === providerId ? { ...r, [field]: clean } : r,
          )
        : [
            ...prev.providerRuntime,
            {
              provider_id: providerId,
              binary: field === "binary" ? clean : null,
              config_dir: field === "config_dir" ? clean : null,
            },
          ];
      return { ...prev, providerRuntime: nextRuntime };
    });
  }

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    await onSave(draft);
    onClose();
  }

  return (
    <div
      role="dialog"
      aria-label="Settings"
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/60 px-4 pt-12 overflow-y-auto"
    >
      <form
        onSubmit={handleSubmit}
        className="mb-12 w-full max-w-2xl space-y-5 rounded-[10px] border border-[var(--border-hover)] bg-[var(--bg-emblem)] p-5 shadow-2xl"
      >
        <div className="flex items-center justify-between border-b border-[var(--border)] pb-3">
          <div>
            <h2 className="text-[14px] font-semibold text-[var(--ink-primary)]">
              Settings
            </h2>
            <p className="text-[11.5px] text-[var(--ink-muted)]">
              Saved locally in{" "}
              <code className="kleiber-mono">~/.kleiber/config.json</code>{" "}
              (never committed to Git).
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-[11px] text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
          >
            Esc
          </button>
        </div>

        <section className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-2">
            <p className="text-[11px] font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              Appearance
            </p>
            <div
              role="group"
              aria-label="Theme mode"
              className="inline-flex rounded-[6px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-0.5"
            >
              {THEMES.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() =>
                    setDraft((prev) => ({ ...prev, theme: item.id }))
                  }
                  className={`rounded-[4px] px-3 py-1 text-[12px] font-medium transition ${
                    draft.theme === item.id
                      ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                      : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
                  }`}
                >
                  {item.label}
                </button>
              ))}
            </div>
          </div>

          <label className="flex flex-col gap-1.5">
            <span className="text-[11px] font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              External Terminal App
            </span>
            <select
              aria-label="Preferred external terminal"
              value={draft.preferredTerminal}
              onChange={(e) =>
                setDraft((prev) => ({
                  ...prev,
                  preferredTerminal: e.target.value as PreferredTerminal,
                }))
              }
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-[12px] text-[var(--ink-primary)]"
            >
              <option value="auto">Auto (iTerm2 / Ghostty / Terminal)</option>
              <option value="iterm">iTerm2</option>
              <option value="terminal">macOS Terminal</option>
              <option value="ghostty">Ghostty</option>
              <option value="warp">Warp</option>
            </select>
          </label>
        </section>

        <section className="space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-[11px] font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
              Connected AI Subscriptions &amp; Providers ({draft.providers.length})
            </p>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={checking}
                onClick={() => void handleRecheck()}
                className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-[11.5px] text-[var(--ink-secondary)] hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)] disabled:opacity-50"
              >
                {checking ? "Checking..." : "Re-check Status"}
              </button>
              <button
                type="button"
                onClick={() => setShowAddProvider((v) => !v)}
                className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-[11.5px] text-[var(--ink-primary)] hover:border-[var(--border-hover)]"
              >
                {showAddProvider ? "Cancel" : "+ Connect Provider"}
              </button>
            </div>
          </div>

          {signinProviderId && (
            <div className="flex h-64 flex-col overflow-hidden rounded-[8px] border border-[var(--blue)]/50 bg-[var(--bg-window)]">
              <div className="flex shrink-0 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-3 py-1.5">
                <span className="kleiber-mono text-[11px] text-[var(--ink-secondary)]">
                  Interactive Sign-in · {signinProviderId}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    setSigninProviderId(null);
                    void handleRecheck();
                  }}
                  className="rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)]"
                >
                  Done &amp; Re-check
                </button>
              </div>
              <EmbeddedTerminal
                tmuxSession={`signin-${signinProviderId}`}
                effectiveTheme={effectiveTheme}
                onAttach={attachSignin}
                onWrite={onPtyWrite}
                onResize={onPtyResize}
                onDetach={onPtyDetach}
                onOpenUrl={onOpenUrl}
                onSubscribeData={onPtySubscribeData}
                onSubscribeExit={onPtySubscribeExit}
                onSubscribeFileDrop={onSubscribeFileDrop}
              />
            </div>
          )}

          {showAddProvider && (
            <div className="space-y-2.5 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3.5">
              <div className="grid gap-2 sm:grid-cols-2">
                <select
                  aria-label="New provider preset"
                  value={newKind}
                  onChange={(e) =>
                    handlePresetChange(e.target.value as ProviderKind)
                  }
                  className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-1.5 text-[12px] text-[var(--ink-primary)]"
                >
                  {PROVIDER_PRESETS.map((preset) => (
                    <option key={preset.kind} value={preset.kind}>
                      {preset.label}
                    </option>
                  ))}
                </select>
                <input
                  type="text"
                  aria-label="New provider name"
                  placeholder="Display name"
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-1.5 text-[12px] text-[var(--ink-primary)]"
                />
              </div>
              <div className="grid gap-2 sm:grid-cols-2">
                <input
                  type="text"
                  aria-label="New provider binary"
                  placeholder="CLI binary (e.g. codex, claude, agy)"
                  value={newBinary}
                  onChange={(e) => setNewBinary(e.target.value)}
                  className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-1.5 text-[11.5px] text-[var(--ink-primary)]"
                />
                <input
                  type="text"
                  aria-label="New provider config dir"
                  placeholder="Optional config dir (e.g. ~/.claude-personal)"
                  value={newConfigDir}
                  onChange={(e) => setNewConfigDir(e.target.value)}
                  className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-1.5 text-[11.5px] text-[var(--ink-primary)]"
                />
              </div>
              <div className="flex justify-end">
                <button
                  type="button"
                  onClick={handleAddProvider}
                  className="h-[28px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-[12px] font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
                >
                  Add Provider
                </button>
              </div>
            </div>
          )}

          <div className="max-h-56 space-y-2 overflow-y-auto pr-1">
            {draft.providers.map((provider) => {
              const runtime = draft.providerRuntime.find(
                (r) => r.provider_id === provider.id,
              );
              const auth = readiness.find((r) => r.provider_id === provider.id);
              const authTone =
                auth?.state === "ready"
                  ? "text-[var(--green)]"
                  : auth
                    ? "text-[var(--amber)]"
                    : "text-[var(--ink-muted)]";
              return (
                <div
                  key={provider.id}
                  className="space-y-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3"
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <p className="truncate text-[12.5px] font-medium text-[var(--ink-primary)]">
                          {provider.display_name}
                        </p>
                        {auth && (
                          <span
                            title={auth.detail}
                            className={`kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-1.5 py-0 text-[10px] ${authTone}`}
                          >
                            {readinessLabel(auth.state)}
                          </span>
                        )}
                      </div>
                      <p className="kleiber-mono text-[10.5px] text-[var(--ink-muted)]">
                        {auth?.detail ??
                          `${provider.kind} · ${provider.models.light} / ${provider.models.standard} / ${provider.models.deep}`}
                      </p>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      {auth?.can_sign_in && (
                        <button
                          type="button"
                          aria-label={`Sign in to ${provider.display_name}`}
                          onClick={() => setSigninProviderId(provider.id)}
                          className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-1 text-[11px] font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)]"
                        >
                          Sign in
                        </button>
                      )}
                      <button
                        type="button"
                        aria-label={`${provider.enabled ? "Disconnect" : "Connect"} ${provider.display_name}`}
                        onClick={() => toggleProvider(provider.id)}
                        className={`rounded-[5px] border px-2.5 py-1 text-[11px] font-medium transition ${
                          provider.enabled
                            ? "border-[var(--green)]/40 bg-[var(--bg-btn)] text-[var(--green)]"
                            : "border-[var(--border)] bg-[var(--bg-sidebar)] text-[var(--ink-muted)]"
                        }`}
                      >
                        {provider.enabled ? "Connected" : "Disconnected"}
                      </button>
                      {draft.providers.length > 1 && (
                        <button
                          type="button"
                          aria-label={`Remove ${provider.display_name}`}
                          onClick={() => removeProvider(provider.id)}
                          className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-1 text-[11px] text-[var(--ink-muted)] hover:text-[var(--amber)]"
                        >
                          Remove
                        </button>
                      )}
                    </div>
                  </div>

                  <div className="grid gap-2 sm:grid-cols-2">
                    <input
                      type="text"
                      aria-label={`Binary for ${provider.display_name}`}
                      placeholder="CLI binary path"
                      value={runtime?.binary ?? ""}
                      onChange={(e) =>
                        updateRuntime(provider.id, "binary", e.target.value)
                      }
                      className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2 py-1 text-[11px] text-[var(--ink-secondary)]"
                    />
                    <input
                      type="text"
                      aria-label={`Config dir for ${provider.display_name}`}
                      placeholder="Isolated config dir (optional)"
                      value={runtime?.config_dir ?? ""}
                      onChange={(e) =>
                        updateRuntime(provider.id, "config_dir", e.target.value)
                      }
                      className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2 py-1 text-[11px] text-[var(--ink-secondary)]"
                    />
                  </div>

                  {quotaDrafts[provider.id] && (
                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-2">
                      <div className="flex flex-wrap items-center gap-3 text-[11px] text-[var(--ink-muted)]">
                        <label className="flex items-center gap-1.5">
                          <span>5h left (%)</span>
                          <input
                            type="number"
                            min={0}
                            max={100}
                            aria-label={`5h quota for ${provider.display_name}`}
                            value={quotaDrafts[provider.id]!.w5h}
                            onChange={(e) => {
                              const val = Math.max(
                                0,
                                Math.min(100, Number(e.target.value) || 0),
                              );
                              setQuotaDrafts((prev) => ({
                                ...prev,
                                [provider.id]: {
                                  ...prev[provider.id]!,
                                  w5h: val,
                                },
                              }));
                            }}
                            className="kleiber-mono w-14 rounded-[4px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-1.5 py-0.5 text-[11px] text-[var(--ink-primary)]"
                          />
                        </label>
                        <label className="flex items-center gap-1.5">
                          <span>Weekly left (%)</span>
                          <input
                            type="number"
                            min={0}
                            max={100}
                            aria-label={`Weekly quota for ${provider.display_name}`}
                            value={quotaDrafts[provider.id]!.weekly}
                            onChange={(e) => {
                              const val = Math.max(
                                0,
                                Math.min(100, Number(e.target.value) || 0),
                              );
                              setQuotaDrafts((prev) => ({
                                ...prev,
                                [provider.id]: {
                                  ...prev[provider.id]!,
                                  weekly: val,
                                },
                              }));
                            }}
                            className="kleiber-mono w-14 rounded-[4px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-1.5 py-0.5 text-[11px] text-[var(--ink-primary)]"
                          />
                        </label>
                      </div>
                      <button
                        type="button"
                        aria-label={`Sync quota for ${provider.display_name}`}
                        onClick={() =>
                          void onCalibrateQuota(
                            provider.id,
                            quotaDrafts[provider.id]!.w5h,
                            quotaDrafts[provider.id]!.weekly,
                          )
                        }
                        className="rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--ink-secondary)] hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
                      >
                        Sync Quotas
                      </button>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </section>

        <section className="grid gap-3 border-t border-[var(--border-subtle)] pt-3.5 sm:grid-cols-2">
          <label className="flex flex-col gap-1 text-[12px] text-[var(--ink-body)]">
            <span>Max Prioritized Focus Projects</span>
            <select
              aria-label="Max prioritized projects"
              value={draft.maxPrioritizedProjects}
              onChange={(e) =>
                setDraft((prev) => ({
                  ...prev,
                  maxPrioritizedProjects: Number(e.target.value),
                }))
              }
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-[12px] text-[var(--ink-primary)]"
            >
              {[1, 2, 3, 4, 5].map((n) => (
                <option key={n} value={n}>
                  {n} projects
                </option>
              ))}
            </select>
          </label>

          <label className="flex items-center gap-2.5 self-end pb-1.5 text-[12px] text-[var(--ink-primary)]">
            <input
              type="checkbox"
              checked={draft.useRtk}
              onChange={(e) =>
                setDraft((prev) => ({ ...prev, useRtk: e.target.checked }))
              }
            />
            Enable rtk (Rust Token Killer CLI compression)
          </label>

          <label className="flex flex-col gap-1 text-[12px] text-[var(--ink-body)]">
            <span>ntfy Server URL</span>
            <input
              type="text"
              value={draft.ntfyServer}
              onChange={(e) =>
                setDraft((prev) => ({ ...prev, ntfyServer: e.target.value }))
              }
              className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-[11.5px] text-[var(--ink-primary)]"
            />
          </label>

          <label className="flex flex-col gap-1 text-[12px] text-[var(--ink-body)]">
            <span>ntfy Mobile Alert Topic (optional)</span>
            <input
              type="text"
              placeholder="e.g. kleiber-alerts"
              value={draft.ntfyTopic ?? ""}
              onChange={(e) =>
                setDraft((prev) => ({
                  ...prev,
                  ntfyTopic: e.target.value.trim() || null,
                }))
              }
              className="kleiber-mono rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-[11.5px] text-[var(--ink-primary)]"
            />
          </label>
        </section>

        <section className="flex flex-wrap items-center justify-between gap-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] px-3.5 py-2.5">
          <div>
            <p className="text-[12px] font-medium text-[var(--ink-primary)]">
              App Updates
            </p>
            <p className="text-[11px] text-[var(--ink-muted)]">
              {updateInfo?.available && updateInfo.latest_version
                ? `Kleiber v${updateInfo.latest_version} is ready to install.`
                : `Running Kleiber v${updateInfo?.current_version ?? "0.1.1"} (signed auto-updater enabled).`}
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => void onCheckUpdate()}
              className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-[11px] text-[var(--ink-secondary)] hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]"
            >
              Check for Updates
            </button>
            {updateInfo?.available && (
              <button
                type="button"
                disabled={installingUpdate}
                onClick={() => void onInstallUpdate()}
                className="rounded-[5px] bg-[var(--btn-primary-bg)] px-2.5 py-1 text-[11px] font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-50"
              >
                {installingUpdate ? "Installing..." : "Download & Restart"}
              </button>
            )}
          </div>
        </section>

        <div className="flex justify-end gap-2 border-t border-[var(--border-subtle)] pt-3">
          <button
            type="button"
            onClick={onClose}
            className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-[12px] text-[var(--ink-primary)]"
          >
            Cancel
          </button>
          <button
            type="submit"
            className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-[12px] font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
          >
            Save Settings
          </button>
        </div>
      </form>
    </div>
  );
}
