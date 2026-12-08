import { describe, expect, it } from "vitest";
import {
  ACCENT_PRESETS,
  accentTokens,
  contrastRatio,
  DEFAULT_APPEARANCE,
  DEFAULT_TERMINAL_FONT_STACK,
  DEFAULT_UI_FONT_STACK,
  filterFonts,
  fontStack,
  isFontMissing,
  normalizeAppearance,
  resolveTerminalTheme,
  TERMINAL_PRESETS,
  uiCssVariables,
} from "./appearance";

const MODES = ["dark", "light"] as const;
// Surfaces on which accent-colored text is hardest to read in each mode.
const HARDEST_SURFACE = { dark: "#303030", light: "#e4e4e7" };

describe("normalizeAppearance", () => {
  it("returns the defaults for missing or corrupt input", () => {
    for (const junk of [undefined, null, 4, "x", [], { ui: 1, terminal: [] }]) {
      expect(normalizeAppearance(junk)).toEqual(DEFAULT_APPEARANCE);
    }
  });

  it("clamps sizes and repairs invalid fields individually", () => {
    const result = normalizeAppearance({
      ui: {
        fontFamily: " Helvetica ",
        fontSize: 99,
        themeMode: "neon",
        accentColor: "#ABCDEF",
      },
      terminal: {
        fontFamily: 'bad"name',
        fontSize: 1,
        lineHeight: 1.4000001,
        colorPreset: "gruvbox",
      },
    });
    expect(result.ui).toEqual({
      fontFamily: "Helvetica",
      fontSize: 18,
      themeMode: "dark",
      accentColor: "#abcdef",
    });
    expect(result.terminal).toEqual({
      fontFamily: null,
      fontSize: 9,
      lineHeight: 1.4,
      colorPreset: "gruvbox",
    });
    const other = normalizeAppearance({
      ui: { fontSize: NaN, themeMode: "system", accentColor: "red" },
      terminal: { lineHeight: 9, colorPreset: "none", fontSize: 14.4 },
    });
    expect(other.ui.fontSize).toBe(13);
    expect(other.ui.themeMode).toBe("system");
    expect(other.ui.accentColor).toBeNull();
    expect(other.terminal).toMatchObject({
      lineHeight: 2,
      fontSize: 14,
      colorPreset: "kleiber",
    });
  });
});

describe("fonts", () => {
  const fonts = [
    { family: "Arial", monospaced: false },
    { family: "Menlo", monospaced: true },
    { family: "Monaco", monospaced: true },
  ];

  it("puts the chosen family before the default stack", () => {
    expect(fontStack(null, DEFAULT_UI_FONT_STACK)).toBe(DEFAULT_UI_FONT_STACK);
    expect(fontStack("Fira Code", DEFAULT_TERMINAL_FONT_STACK)).toBe(
      `"Fira Code", ${DEFAULT_TERMINAL_FONT_STACK}`,
    );
  });

  it("filters by name and monospace flag", () => {
    expect(filterFonts(fonts, "MON", false).map((f) => f.family)).toEqual([
      "Monaco",
    ]);
    expect(filterFonts(fonts, " ", true).map((f) => f.family)).toEqual([
      "Menlo",
      "Monaco",
    ]);
  });

  it("detects an uninstalled selection only once the catalog is known", () => {
    expect(isFontMissing("Gone", fonts)).toBe(true);
    expect(isFontMissing("Menlo", fonts)).toBe(false);
    expect(isFontMissing(null, fonts)).toBe(false);
    expect(isFontMissing("Gone", [])).toBe(false);
  });
});

describe("colors", () => {
  it("computes WCAG contrast", () => {
    expect(contrastRatio("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrastRatio("#ffffff", "#ffffff")).toBeCloseTo(1);
  });

  it.each(MODES)("keeps every built-in accent readable in %s mode", (mode) => {
    const extremes = ["#000000", "#ffffff", "#ffff00", "#000080"];
    for (const color of [...ACCENT_PRESETS.map((a) => a.color), ...extremes]) {
      const tokens = accentTokens(color, mode);
      expect(
        contrastRatio(tokens.accent, HARDEST_SURFACE[mode]),
      ).toBeGreaterThanOrEqual(4.5);
      for (const surface of [tokens.accent, tokens.hover]) {
        expect(contrastRatio(tokens.ink, surface)).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it.each(MODES)("keeps every terminal preset readable in %s mode", (mode) => {
    for (const preset of TERMINAL_PRESETS) {
      const theme = resolveTerminalTheme(preset.id, mode);
      expect(
        contrastRatio(theme.foreground, theme.background),
      ).toBeGreaterThanOrEqual(7);
      const isLight = contrastRatio(theme.background, "#000000") > 10;
      expect(isLight).toBe(mode === "light");
    }
  });

  it("preserves the original Kleiber terminal palettes", () => {
    expect(resolveTerminalTheme("kleiber", "dark")).toMatchObject({
      background: "#151515",
      foreground: "#f5f5f5",
    });
    expect(resolveTerminalTheme("kleiber", "light")).toMatchObject({
      background: "#ffffff",
      foreground: "#141416",
      white: "#3f3f46",
      brightWhite: "#27272a",
    });
  });
});

describe("uiCssVariables", () => {
  it("overrides nothing but the neutral scale for the defaults", () => {
    expect(uiCssVariables(DEFAULT_APPEARANCE.ui, "dark")).toEqual({
      "--ui-font-scale": "1",
      "--font-sans": null,
      "--blue": null,
      "--btn-primary-bg": null,
      "--btn-primary-hover": null,
      "--btn-primary-ink": null,
      "accent-color": null,
    });
  });

  it("maps font, size, and accent to CSS tokens", () => {
    const vars = uiCssVariables(
      {
        fontFamily: "Avenir",
        fontSize: 15,
        themeMode: "light",
        accentColor: "#2563eb",
      },
      "light",
    );
    const tokens = accentTokens("#2563eb", "light");
    expect(vars).toEqual({
      "--ui-font-scale": String(15 / 13),
      "--font-sans": `"Avenir", ${DEFAULT_UI_FONT_STACK}`,
      "--blue": tokens.accent,
      "--btn-primary-bg": tokens.accent,
      "--btn-primary-hover": tokens.hover,
      "--btn-primary-ink": tokens.ink,
      "accent-color": tokens.accent,
    });
  });
});
