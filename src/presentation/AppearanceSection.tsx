import { useEffect, useState } from "react";
import {
  ACCENT_PRESETS,
  DEFAULT_APPEARANCE,
  DEFAULT_TERMINAL_FONT_STACK,
  filterFonts,
  fontStack,
  isFontMissing,
  LINE_HEIGHT,
  resolveTerminalTheme,
  TERMINAL_FONT_SIZE,
  TERMINAL_PRESETS,
  UI_FONT_SIZE,
  type AppearanceSettings,
  type EffectiveTheme,
  type FontFamily,
  type TerminalAppearance,
  type TerminalPresetId,
  type ThemeMode,
  type UiAppearance,
} from "../domain/appearance";

interface AppearanceSectionProps {
  appearance: AppearanceSettings;
  effectiveTheme: EffectiveTheme;
  onChange: (next: AppearanceSettings) => void;
  onListFonts: () => Promise<FontFamily[]>;
}

const THEMES: { id: ThemeMode; label: string }[] = [
  { id: "dark", label: "Dark" },
  { id: "light", label: "Light" },
  { id: "system", label: "System" },
];

const HEADING =
  "text-ui-11 font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]";
const CONTROL =
  "rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-primary)]";
const BUTTON =
  "rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-ui-11 text-[var(--ink-secondary)] hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]";

export function AppearanceSection({
  appearance,
  effectiveTheme,
  onChange,
  onListFonts,
}: AppearanceSectionProps) {
  const { ui, terminal } = appearance;
  const [fonts, setFonts] = useState<FontFamily[]>([]);
  const [fontsFailed, setFontsFailed] = useState(false);
  const [showAllFonts, setShowAllFonts] = useState(false);

  useEffect(() => {
    let active = true;
    onListFonts()
      .then((list) => {
        if (active) setFonts(list);
      })
      .catch(() => {
        if (active) setFontsFailed(true);
      });
    return () => {
      active = false;
    };
  }, [onListFonts]);

  const setUi = (patch: Partial<UiAppearance>) =>
    onChange({ ...appearance, ui: { ...ui, ...patch } });
  const setTerminal = (patch: Partial<TerminalAppearance>) =>
    onChange({ ...appearance, terminal: { ...terminal, ...patch } });
  const palette = resolveTerminalTheme(terminal.colorPreset, effectiveTheme);

  return (
    <section
      aria-label="Appearance"
      className="space-y-3 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3.5"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <p className={HEADING}>Appearance</p>
          <p className="text-ui-11 text-[var(--ink-muted)]">
            Changes apply and save immediately.
          </p>
        </div>
        <button
          type="button"
          className={BUTTON}
          onClick={() => onChange(DEFAULT_APPEARANCE)}
        >
          Reset to defaults
        </button>
      </div>
      {fontsFailed && (
        <p className="text-ui-11 text-[var(--amber)]">
          Could not list the installed fonts.
        </p>
      )}

      <div className="grid gap-4 sm:grid-cols-2">
        <div className="space-y-2.5">
          <p className={HEADING}>Interface</p>
          <div
            role="group"
            aria-label="Theme mode"
            className="inline-flex rounded-[6px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-0.5"
          >
            {THEMES.map((item) => (
              <button
                key={item.id}
                type="button"
                aria-pressed={ui.themeMode === item.id}
                onClick={() => setUi({ themeMode: item.id })}
                className={`rounded-[4px] px-3 py-1 text-ui-12 font-medium transition ${
                  ui.themeMode === item.id
                    ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                    : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
                }`}
              >
                {item.label}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              aria-label="Default accent"
              aria-pressed={ui.accentColor === null}
              className={BUTTON}
              onClick={() => setUi({ accentColor: null })}
            >
              Default
            </button>
            {ACCENT_PRESETS.map((accent) => (
              <button
                key={accent.color}
                type="button"
                aria-label={`${accent.label} accent`}
                aria-pressed={ui.accentColor === accent.color}
                title={accent.label}
                onClick={() => setUi({ accentColor: accent.color })}
                style={{ background: accent.color }}
                className={`h-5 w-5 rounded-full border-2 ${
                  ui.accentColor === accent.color
                    ? "border-[var(--ink-primary)]"
                    : "border-transparent"
                }`}
              />
            ))}
            <input
              type="color"
              aria-label="Custom accent color"
              value={ui.accentColor ?? "#388bfd"}
              onChange={(e) => setUi({ accentColor: e.target.value })}
              className="h-6 w-8 bg-transparent"
            />
          </div>

          <Slider
            label="UI font size"
            value={ui.fontSize}
            range={UI_FONT_SIZE}
            step={1}
            unit="px"
            onChange={(fontSize) => setUi({ fontSize })}
          />
          <FontPicker
            label="UI font"
            defaultName="Inter"
            fonts={fonts}
            monospacedOnly={false}
            selected={ui.fontFamily}
            onSelect={(fontFamily) => setUi({ fontFamily })}
          />
        </div>

        <div className="space-y-2.5">
          <p className={HEADING}>Terminal</p>
          <select
            aria-label="Terminal color preset"
            value={terminal.colorPreset}
            onChange={(e) =>
              setTerminal({ colorPreset: e.target.value as TerminalPresetId })
            }
            className={`w-full ${CONTROL}`}
          >
            {TERMINAL_PRESETS.map((preset) => (
              <option key={preset.id} value={preset.id}>
                {preset.label}
              </option>
            ))}
          </select>
          <Slider
            label="Terminal font size"
            value={terminal.fontSize}
            range={TERMINAL_FONT_SIZE}
            step={1}
            unit="px"
            onChange={(fontSize) => setTerminal({ fontSize })}
          />
          <Slider
            label="Line height"
            value={terminal.lineHeight}
            range={LINE_HEIGHT}
            step={0.02}
            unit=""
            onChange={(lineHeight) => setTerminal({ lineHeight })}
          />
          <FontPicker
            label="Terminal font"
            defaultName="JetBrains Mono"
            fonts={fonts}
            monospacedOnly={!showAllFonts}
            selected={terminal.fontFamily}
            onSelect={(fontFamily) => setTerminal({ fontFamily })}
          />
          <label className="flex items-center gap-2 text-ui-11 text-[var(--ink-body)]">
            <input
              type="checkbox"
              checked={showAllFonts}
              onChange={(e) => setShowAllFonts(e.target.checked)}
            />
            Show all fonts
          </label>
        </div>
      </div>

      <pre
        data-testid="terminal-preview"
        className="overflow-x-auto rounded-[6px] border border-[var(--border)] p-3"
        style={{
          background: palette.background,
          color: palette.foreground,
          fontFamily: fontStack(
            terminal.fontFamily,
            DEFAULT_TERMINAL_FONT_STACK,
          ),
          fontSize: `${terminal.fontSize}px`,
          lineHeight: terminal.lineHeight,
        }}
      >
        <span style={{ color: palette.green }}>$</span> sh .gate{"\n"}
        <span style={{ color: palette.blue }}>info</span> 0O 1lI {"{ } => !="}
        {"\n"}
        <span style={{ color: palette.yellow }}>warn</span>{" "}
        <span style={{ color: palette.red }}>error</span>{" "}
        <span style={{ color: palette.magenta }}>magenta</span>{" "}
        <span style={{ color: palette.cyan }}>cyan</span>
      </pre>
    </section>
  );
}

function Slider({
  label,
  value,
  range,
  step,
  unit,
  onChange,
}: {
  label: string;
  value: number;
  range: { min: number; max: number };
  step: number;
  unit: string;
  onChange: (next: number) => void;
}) {
  return (
    <label className="flex items-center gap-2 text-ui-11 text-[var(--ink-body)]">
      <span className="w-28 shrink-0">{label}</span>
      <input
        type="range"
        aria-label={label}
        min={range.min}
        max={range.max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="min-w-0 flex-1"
      />
      <span className="kleiber-mono w-10 text-right">
        {value}
        {unit}
      </span>
    </label>
  );
}

function FontPicker({
  label,
  defaultName,
  fonts,
  monospacedOnly,
  selected,
  onSelect,
}: {
  label: string;
  defaultName: string;
  fonts: FontFamily[];
  monospacedOnly: boolean;
  selected: string | null;
  onSelect: (family: string | null) => void;
}) {
  const [query, setQuery] = useState("");
  const options = [
    { value: null, name: `Default (${defaultName})` },
    ...filterFonts(fonts, query, monospacedOnly).map((f) => ({
      value: f.family,
      name: f.family,
    })),
  ];

  return (
    <div className="space-y-1">
      <input
        type="search"
        aria-label={`Search ${label.replace(/^Terminal/, "terminal")}`}
        placeholder={`Search ${label.replace(/^Terminal/, "terminal")}…`}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        // Enter must not submit the surrounding settings form.
        onKeyDown={(e) => {
          if (e.key === "Enter") e.preventDefault();
        }}
        className={`w-full ${CONTROL}`}
      />
      <div
        role="listbox"
        aria-label={label}
        className="h-32 overflow-y-auto rounded-[5px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-1"
      >
        {options.map((option) => (
          <button
            key={option.value ?? ""}
            type="button"
            role="option"
            aria-selected={selected === option.value}
            onClick={() => onSelect(option.value)}
            className={`block w-full truncate rounded-[4px] px-2 py-0.5 text-left text-ui-12 ${
              selected === option.value
                ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                : "text-[var(--ink-body)] hover:bg-[var(--bg-hover)]"
            }`}
          >
            {option.name}
          </button>
        ))}
      </div>
      {isFontMissing(selected, fonts) && (
        <p className="text-ui-11 text-[var(--amber)]">
          {selected} is not installed; using the default.
        </p>
      )}
    </div>
  );
}
