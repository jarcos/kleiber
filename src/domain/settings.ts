import type { ThemeMode } from "./appearance";
import type { ProviderKind, ProviderProfile } from "./health";

export type { ThemeMode };

export type PreferredTerminal =
  | "auto"
  | "iterm"
  | "terminal"
  | "ghostty"
  | "warp";

/** Provider-neutral permission mode of new interactive agent terminals. */
export type TerminalPermissionMode = "ask" | "auto" | "skip";

export type ProviderReadinessState =
  | "ready"
  | "sign_in_required"
  | "cli_not_found"
  | "unsupported";

export interface ProviderReadiness {
  provider_id: string;
  display_name: string;
  state: ProviderReadinessState;
  detail: string;
  can_sign_in: boolean;
}

export interface UpdateInfo {
  available: boolean;
  current_version: string;
  latest_version: string | null;
  notes: string | null;
}

export function readinessLabel(state: ProviderReadinessState): string {
  switch (state) {
    case "ready":
      return "Ready";
    case "sign_in_required":
      return "Sign-in required";
    case "cli_not_found":
      return "CLI not found";
    case "unsupported":
      return "Manual setup";
  }
}

export interface ProviderRuntimeSettings {
  provider_id: string;
  binary: string | null;
  config_dir: string | null;
}

export interface McpServerSpec {
  name: string;
  capabilities: string[];
  estimated_schema_tokens: number;
  projects?: string[];
  command?: string | null;
  args?: string[];
  env_file?: string | null;
}

export interface AppSettings {
  dataDir: string;
  defaultWorkspacesDir?: string | null;
  theme: ThemeMode;
  preferredTerminal: PreferredTerminal;
  maxPrioritizedProjects: number;
  providers: ProviderProfile[];
  providerRuntime: ProviderRuntimeSettings[];
  mcpCatalog: McpServerSpec[];
  useRtk: boolean;
  ntfyTopic: string | null;
  ntfyServer: string;
  terminalPermissionMode: TerminalPermissionMode;
}

export interface ProviderPreset {
  kind: ProviderKind;
  label: string;
  defaultBinary: string;
  defaultConfigDir: string | null;
  models: { light: string; standard: string; deep: string };
}

export const PROVIDER_PRESETS: ProviderPreset[] = [
  {
    kind: "claude_cli",
    label: "Claude Code (Claude Pro / Max)",
    defaultBinary: "claude",
    defaultConfigDir: null,
    models: { light: "sonnet", standard: "sonnet", deep: "opus" },
  },
  {
    kind: "agy_cli",
    label: "Antigravity (Google AI Pro)",
    defaultBinary: "agy",
    defaultConfigDir: null,
    models: {
      light: "gemini-4-hydrogen-low",
      standard: "gemini-4-carbon-medium",
      deep: "gemini-4-neon-high",
    },
  },
  {
    kind: "codex_cli",
    label: "Codex CLI (ChatGPT Plus / Pro)",
    defaultBinary: "codex",
    defaultConfigDir: null,
    // Models a ChatGPT sign-in accepts (`codex debug models`); edit in Settings when they change.
    models: {
      light: "gpt-6-luna",
      standard: "gpt-6.2-sol",
      deep: "gpt-6.3-astra",
    },
  },
  {
    kind: "open_ai_compatible_api",
    label: "OpenRouter / OpenAI-Compatible API",
    defaultBinary: "",
    defaultConfigDir: null,
    models: {
      light: "google/gemini-2.5-flash",
      standard: "anthropic/claude-sonnet-4",
      deep: "anthropic/claude-opus-4",
    },
  },
  {
    kind: "acp",
    label: "ACP Agent (JSON-RPC stdio)",
    defaultBinary: "opencode",
    defaultConfigDir: null,
    models: { light: "fast", standard: "balanced", deep: "reasoning" },
  },
  {
    kind: "custom_cli",
    label: "Custom CLI Agent",
    defaultBinary: "my-agent",
    defaultConfigDir: null,
    models: { light: "small", standard: "medium", deep: "large" },
  },
];

export function resolveEffectiveTheme(
  mode: ThemeMode,
  systemPrefersDark: boolean,
): "dark" | "light" {
  if (mode === "system") {
    return systemPrefersDark ? "dark" : "light";
  }
  return mode;
}

export function createProviderFromPreset(
  kind: ProviderKind,
  displayName: string,
  binary: string,
  configDir: string,
): { profile: ProviderProfile; runtime: ProviderRuntimeSettings } {
  const preset =
    PROVIDER_PRESETS.find((p) => p.kind === kind) ?? PROVIDER_PRESETS[0]!;
  const cleanName = displayName.trim() || preset.label;
  const slug = cleanName
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
  const id = `${slug || "provider"}-${Date.now()}`;

  return {
    profile: {
      id,
      display_name: cleanName,
      kind,
      enabled: true,
      available_quota_pct: 100,
      models: { ...preset.models },
    },
    runtime: {
      provider_id: id,
      binary: binary.trim() || null,
      config_dir: configDir.trim() || null,
    },
  };
}
