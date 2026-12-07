export type ProviderKind =
  | "claude_cli"
  | "agy_cli"
  | "codex_cli"
  | "open_ai_compatible_api"
  | "acp"
  | "custom_cli";

export type TaskComplexity = "light" | "standard" | "deep";

export type ModelEffort = "low" | "medium" | "high";

export interface ModelTiers {
  light: string;
  standard: string;
  deep: string;
}

export interface ProviderProfile {
  id: string;
  display_name: string;
  kind: ProviderKind;
  enabled: boolean;
  available_quota_pct: number;
  models: ModelTiers;
}

export interface HealthSummary {
  app_name: string;
  version: string;
  configured_providers: ProviderProfile[];
  open_source_mode: boolean;
}

export interface ModelRecommendation {
  provider_id: string;
  provider_name: string;
  provider_kind: ProviderKind;
  model: string;
  effort: ModelEffort;
  reason: string;
}

export function providerKindLabel(kind: ProviderKind): string {
  switch (kind) {
    case "claude_cli":
      return "Claude CLI";
    case "agy_cli":
      return "Antigravity CLI";
    case "codex_cli":
      return "Codex CLI";
    case "open_ai_compatible_api":
      return "OpenAI-Compatible API";
    case "acp":
      return "ACP Agent";
    case "custom_cli":
      return "Custom CLI";
  }
}

export function complexityLabel(complexity: TaskComplexity): string {
  switch (complexity) {
    case "light":
      return "Light";
    case "standard":
      return "Standard";
    case "deep":
      return "Deep";
  }
}

export function effortLabel(effort: ModelEffort): string {
  switch (effort) {
    case "low":
      return "Low effort";
    case "medium":
      return "Medium effort";
    case "high":
      return "High effort";
  }
}
