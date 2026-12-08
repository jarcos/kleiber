// Appearance preferences: validation, palettes, and their mapping to UI tokens.
// Mirrors the Rust value object, which re-validates everything it persists.

export type ThemeMode = "dark" | "light" | "system";
export type EffectiveTheme = "dark" | "light";

export type TerminalPresetId =
  | "kleiber"
  | "solarized"
  | "gruvbox"
  | "dracula"
  | "high_contrast";

export interface UiAppearance {
  fontFamily: string | null;
  fontSize: number;
  themeMode: ThemeMode;
  accentColor: string | null;
}

export interface TerminalAppearance {
  fontFamily: string | null;
  fontSize: number;
  lineHeight: number;
  colorPreset: TerminalPresetId;
}

export interface AppearanceSettings {
  ui: UiAppearance;
  terminal: TerminalAppearance;
}

export interface FontFamily {
  family: string;
  monospaced: boolean;
}

export const UI_FONT_SIZE = { min: 11, max: 18, default: 13 } as const;
export const TERMINAL_FONT_SIZE = { min: 9, max: 24, default: 12 } as const;
export const LINE_HEIGHT = { min: 1, max: 2, default: 1.32 } as const;

export const DEFAULT_UI_FONT_STACK =
  '"Inter", -apple-system, BlinkMacSystemFont, sans-serif';
export const DEFAULT_TERMINAL_FONT_STACK =
  '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace';

export const DEFAULT_APPEARANCE: AppearanceSettings = {
  ui: {
    fontFamily: null,
    fontSize: UI_FONT_SIZE.default,
    themeMode: "dark",
    accentColor: null,
  },
  terminal: {
    fontFamily: null,
    fontSize: TERMINAL_FONT_SIZE.default,
    lineHeight: LINE_HEIGHT.default,
    colorPreset: "kleiber",
  },
};

export const ACCENT_PRESETS = [
  { label: "Blue", color: "#2563eb" },
  { label: "Purple", color: "#7c3aed" },
  { label: "Pink", color: "#db2777" },
  { label: "Orange", color: "#ea580c" },
  { label: "Green", color: "#16a34a" },
  { label: "Teal", color: "#0d9488" },
] as const;

export interface TerminalTheme {
  background: string;
  foreground: string;
  cursor: string;
  cursorAccent: string;
  selectionBackground: string;
  black: string;
  red: string;
  green: string;
  yellow: string;
  blue: string;
  magenta: string;
  cyan: string;
  white: string;
  brightBlack: string;
  brightRed: string;
  brightGreen: string;
  brightYellow: string;
  brightBlue: string;
  brightMagenta: string;
  brightCyan: string;
  brightWhite: string;
}

/** `ansi` lists the 16 colors in xterm order, space separated. */
function palette(
  background: string,
  foreground: string,
  selectionBackground: string,
  ansi: string,
): TerminalTheme {
  const [
    black,
    red,
    green,
    yellow,
    blue,
    magenta,
    cyan,
    white,
    brightBlack,
    brightRed,
    brightGreen,
    brightYellow,
    brightBlue,
    brightMagenta,
    brightCyan,
    brightWhite,
  ] = ansi.split(" ") as [
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
  ];
  return {
    background,
    foreground,
    cursor: foreground,
    cursorAccent: background,
    selectionBackground,
    black,
    red,
    green,
    yellow,
    blue,
    magenta,
    cyan,
    white,
    brightBlack,
    brightRed,
    brightGreen,
    brightYellow,
    brightBlue,
    brightMagenta,
    brightCyan,
    brightWhite,
  };
}

export const TERMINAL_PRESETS: {
  id: TerminalPresetId;
  label: string;
  dark: TerminalTheme;
  light: TerminalTheme;
}[] = [
  {
    id: "kleiber",
    label: "Kleiber",
    dark: palette(
      "#151515",
      "#f5f5f5",
      "#388bfd55",
      "#1c1c1c #f85149 #3fb950 #d29922 #58a6ff #bc8cff #39c5cf #e5e5e5 #8b949e #ff7b72 #56d364 #e3b341 #79c0ff #d2a8ff #56d4dd #ffffff",
    ),
    light: palette(
      "#ffffff",
      "#141416",
      "#2563eb33",
      "#18181b #b91c1c #15803d #a16207 #1d4ed8 #6d28d9 #0e7490 #3f3f46 #52525b #991b1b #166534 #854d0e #1e40af #5b21b6 #155e75 #27272a",
    ),
  },
  {
    id: "solarized",
    label: "Solarized",
    dark: palette(
      "#002b36",
      "#d5dede",
      "#268bd255",
      "#073642 #dc322f #859900 #b58900 #268bd2 #d33682 #2aa198 #eee8d5 #839496 #cb4b16 #a3b800 #d9a600 #4aa8e8 #8a8fe0 #35c7bc #fdf6e3",
    ),
    light: palette(
      "#fdf6e3",
      "#073642",
      "#268bd233",
      "#073642 #b02825 #5f6d00 #8a6800 #1b6497 #a32a65 #1d7069 #586e75 #4a5d63 #9d3911 #4b5600 #6e5300 #155078 #54589f #165651 #002b36",
    ),
  },
  {
    id: "gruvbox",
    label: "Gruvbox",
    dark: palette(
      "#282828",
      "#ebdbb2",
      "#83a59855",
      "#3c3836 #fb4934 #b8bb26 #fabd2f #83a598 #d3869b #8ec07c #d5c4a1 #a89984 #ff6e5e #d0d43c #ffd25c #a0c4b8 #e6a5b8 #abd99a #fbf1c7",
    ),
    light: palette(
      "#fbf1c7",
      "#282828",
      "#07667833",
      "#282828 #9d0006 #5f5a00 #8a5a10 #076678 #8f3f71 #316a49 #504945 #665c54 #7c0005 #4a4600 #6e470c #054f5d #703158 #265339 #3c3836",
    ),
  },
  {
    id: "dracula",
    label: "Dracula",
    dark: palette(
      "#282a36",
      "#f8f8f2",
      "#bd93f955",
      "#21222c #ff5555 #50fa7b #f1fa8c #bd93f9 #ff79c6 #8be9fd #f8f8f2 #8b95bd #ff6e6e #69ff94 #ffffa5 #d6acff #ff92df #a4ffff #ffffff",
    ),
    light: palette(
      "#fffbeb",
      "#1f1f1f",
      "#644ac933",
      "#1f1f1f #b2282f #14710a #7a6200 #5a3fc0 #a3144d #036a96 #3d3d3d #6c664b #8f2026 #105a08 #624e00 #48329a #82103e #025578 #2a2a2a",
    ),
  },
  {
    id: "high_contrast",
    label: "High Contrast",
    dark: palette(
      "#000000",
      "#ffffff",
      "#ffffff55",
      "#000000 #ff6b6b #4ade80 #fde047 #7cb7ff #e4a0ff #67e8f9 #ffffff #a3a3a3 #ff8f8f #86efac #fef08a #a8d0ff #efc1ff #a5f3fc #ffffff",
    ),
    light: palette(
      "#ffffff",
      "#000000",
      "#00000033",
      "#000000 #990000 #005c00 #6b4e00 #003399 #6b0080 #005566 #1a1a1a #404040 #7a0000 #004a00 #553e00 #00297a #560066 #004452 #000000",
    ),
  },
];

export function resolveTerminalTheme(
  presetId: TerminalPresetId,
  mode: EffectiveTheme,
): TerminalTheme {
  const preset =
    TERMINAL_PRESETS.find((p) => p.id === presetId) ?? TERMINAL_PRESETS[0]!;
  return preset[mode];
}

function record(value: unknown): Record<string, unknown> {
  return typeof value === "object" && value !== null
    ? (value as Record<string, unknown>)
    : {};
}

export function parseHexColor(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const clean = value.trim().toLowerCase();
  return /^#[0-9a-f]{6}$/.test(clean) ? clean : null;
}

function parseFontFamily(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const name = value.trim();
  return name && name.length <= 100 && !/[\u0000-\u001f"';{}\\]/.test(name)
    ? name
    : null;
}

function clamp(
  value: unknown,
  range: { min: number; max: number; default: number },
  decimals: number,
): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return range.default;
  }
  const clamped = Math.min(range.max, Math.max(range.min, value));
  return Number(clamped.toFixed(decimals));
}

/** Turns any input into valid settings, repairing field by field. */
export function normalizeAppearance(input: unknown): AppearanceSettings {
  const ui = record(record(input).ui);
  const terminal = record(record(input).terminal);
  const themeMode = (["dark", "light", "system"] as const).find(
    (m) => m === ui.themeMode,
  );
  const preset = TERMINAL_PRESETS.find((p) => p.id === terminal.colorPreset);
  return {
    ui: {
      fontFamily: parseFontFamily(ui.fontFamily),
      fontSize: clamp(ui.fontSize, UI_FONT_SIZE, 0),
      themeMode: themeMode ?? DEFAULT_APPEARANCE.ui.themeMode,
      accentColor: parseHexColor(ui.accentColor),
    },
    terminal: {
      fontFamily: parseFontFamily(terminal.fontFamily),
      fontSize: clamp(terminal.fontSize, TERMINAL_FONT_SIZE, 0),
      lineHeight: clamp(terminal.lineHeight, LINE_HEIGHT, 2),
      colorPreset: preset?.id ?? DEFAULT_APPEARANCE.terminal.colorPreset,
    },
  };
}

/** CSS font stack; the default stack covers an uninstalled family. */
export function fontStack(family: string | null, fallback: string): string {
  return family ? `"${family}", ${fallback}` : fallback;
}

export function filterFonts(
  fonts: FontFamily[],
  query: string,
  monospacedOnly: boolean,
): FontFamily[] {
  const needle = query.trim().toLowerCase();
  return fonts.filter(
    (f) =>
      (!monospacedOnly || f.monospaced) &&
      f.family.toLowerCase().includes(needle),
  );
}

export function isFontMissing(
  family: string | null,
  installed: FontFamily[],
): boolean {
  return (
    family !== null &&
    installed.length > 0 &&
    !installed.some((f) => f.family === family)
  );
}

function channels(hex: string): number[] {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
}

function luminance(hex: string): number {
  const [r, g, b] = channels(hex).map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrastRatio(a: string, b: string): number {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [
    number,
    number,
  ];
  return (high + 0.05) / (low + 0.05);
}

function mix(color: string, target: string, amount: number): string {
  const to = channels(target);
  return `#${channels(color)
    .map((c, i) =>
      Math.round(c + (to[i]! - c) * amount)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
}

/**
 * Derives readable accent tokens: the accent is shifted until it reads as text
 * on the hardest surface of the mode, and the ink on top of it is picked to match.
 */
export function accentTokens(color: string, mode: EffectiveTheme) {
  const surface = mode === "dark" ? "#303030" : "#e4e4e7";
  const toward = mode === "dark" ? "#ffffff" : "#000000";
  let accent = color;
  for (let step = 1; contrastRatio(accent, surface) < 4.5; step++) {
    accent = mix(color, toward, step / 20);
  }
  const ink =
    contrastRatio("#ffffff", accent) >= contrastRatio("#000000", accent)
      ? "#ffffff"
      : "#000000";
  const hover = mix(accent, ink === "#ffffff" ? "#000000" : "#ffffff", 0.12);
  return { accent, hover, ink };
}

/** CSS properties for the document root; `null` restores the stylesheet value. */
export function uiCssVariables(
  ui: UiAppearance,
  mode: EffectiveTheme,
): Record<string, string | null> {
  const tokens = ui.accentColor ? accentTokens(ui.accentColor, mode) : null;
  return {
    "--ui-font-scale": String(ui.fontSize / UI_FONT_SIZE.default),
    "--font-sans": ui.fontFamily
      ? fontStack(ui.fontFamily, DEFAULT_UI_FONT_STACK)
      : null,
    "--blue": tokens?.accent ?? null,
    "--btn-primary-bg": tokens?.accent ?? null,
    "--btn-primary-hover": tokens?.hover ?? null,
    "--btn-primary-ink": tokens?.ink ?? null,
    "accent-color": tokens?.accent ?? null,
  };
}
