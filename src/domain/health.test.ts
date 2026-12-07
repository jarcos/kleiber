import { describe, expect, it } from "vitest";
import { complexityLabel, effortLabel, providerKindLabel } from "./health";

describe("Kleiber routing and health domain labels", () => {
  it("formats all supported provider adapter kinds", () => {
    expect(providerKindLabel("claude_cli")).toBe("Claude CLI");
    expect(providerKindLabel("agy_cli")).toBe("Antigravity CLI");
    expect(providerKindLabel("codex_cli")).toBe("Codex CLI");
    expect(providerKindLabel("open_ai_compatible_api")).toBe(
      "OpenAI-Compatible API",
    );
    expect(providerKindLabel("acp")).toBe("ACP Agent");
    expect(providerKindLabel("custom_cli")).toBe("Custom CLI");
  });

  it("formats all complexity and effort levels", () => {
    expect(complexityLabel("light")).toBe("Light");
    expect(complexityLabel("standard")).toBe("Standard");
    expect(complexityLabel("deep")).toBe("Deep");

    expect(effortLabel("low")).toBe("Low effort");
    expect(effortLabel("medium")).toBe("Medium effort");
    expect(effortLabel("high")).toBe("High effort");
  });
});
