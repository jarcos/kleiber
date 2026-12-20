import { describe, expect, it } from "vitest";
import {
  createProviderFromPreset,
  PROVIDER_PRESETS,
  readinessLabel,
  resolveEffectiveTheme,
} from "./settings";

describe("settings pure domain helpers", () => {
  it("resolves dark, light, and system themes accurately", () => {
    expect(resolveEffectiveTheme("dark", false)).toBe("dark");
    expect(resolveEffectiveTheme("light", true)).toBe("light");
    expect(resolveEffectiveTheme("system", true)).toBe("dark");
    expect(resolveEffectiveTheme("system", false)).toBe("light");

    expect(readinessLabel("ready")).toBe("Ready");
    expect(readinessLabel("sign_in_required")).toBe("Sign-in required");
    expect(readinessLabel("cli_not_found")).toBe("CLI not found");
    expect(readinessLabel("unsupported")).toBe("Manual setup");
  });

  it("creates new provider profiles and runtime specs from presets", () => {
    expect(PROVIDER_PRESETS.length).toBeGreaterThanOrEqual(5);

    const created = createProviderFromPreset(
      "codex_cli",
      "My ChatGPT Pro",
      "codex",
      "",
    );
    expect(created.profile.kind).toBe("codex_cli");
    expect(created.profile.enabled).toBe(true);
    expect(created.profile.models.deep).toBe("gpt-6.3-astra");
    expect(created.runtime.binary).toBe("codex");
    expect(created.runtime.config_dir).toBeNull();
  });
});
