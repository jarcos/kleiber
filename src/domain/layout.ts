// Window layout preferences: collapsed rails, resizable column widths, and the
// grid they produce. Mirrors the Rust value object, which re-validates on save.

export type PanelId = "projectsSidebar" | "agentsColumn";

export interface PanelLayout {
  collapsed: boolean;
  width: number;
}

export interface LayoutSettings {
  projectsSidebar: PanelLayout;
  agentsColumn: PanelLayout;
}

export interface WidthLimits {
  min: number;
  max: number;
  default: number;
}

export const PANEL_LIMITS: Record<PanelId, WidthLimits> = {
  projectsSidebar: { min: 180, max: 420, default: 248 },
  agentsColumn: { min: 240, max: 560, default: 320 },
};

/** Width of a collapsed panel's rail. */
export const COLLAPSED_RAIL_WIDTH = 56;

export const DEFAULT_LAYOUT: LayoutSettings = {
  projectsSidebar: { collapsed: false, width: PANEL_LIMITS.projectsSidebar.default },
  agentsColumn: { collapsed: false, width: PANEL_LIMITS.agentsColumn.default },
};

export function clampPanelWidth(panel: PanelId, width: number): number {
  const { min, max, default: fallback } = PANEL_LIMITS[panel];
  if (!Number.isFinite(width)) return fallback;
  return Math.min(max, Math.max(min, Math.round(width)));
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function normalizePanel(panel: PanelId, value: unknown): PanelLayout {
  const raw = isRecord(value) ? value : {};
  return {
    collapsed: raw.collapsed === true,
    width:
      typeof raw.width === "number"
        ? clampPanelWidth(panel, raw.width)
        : PANEL_LIMITS[panel].default,
  };
}

/** Builds valid layout settings from untrusted input, repairing field by field. */
export function normalizeLayout(value: unknown): LayoutSettings {
  const raw = isRecord(value) ? value : {};
  return {
    projectsSidebar: normalizePanel("projectsSidebar", raw.projectsSidebar),
    agentsColumn: normalizePanel("agentsColumn", raw.agentsColumn),
  };
}

function withPanel(
  layout: LayoutSettings,
  panel: PanelId,
  patch: Partial<PanelLayout>,
): LayoutSettings {
  return { ...layout, [panel]: { ...layout[panel], ...patch } };
}

export function setCollapsed(
  layout: LayoutSettings,
  panel: PanelId,
  collapsed: boolean,
): LayoutSettings {
  return withPanel(layout, panel, { collapsed });
}

export function toggleCollapsed(
  layout: LayoutSettings,
  panel: PanelId,
): LayoutSettings {
  return setCollapsed(layout, panel, !layout[panel].collapsed);
}

export function resizePanel(
  layout: LayoutSettings,
  panel: PanelId,
  width: number,
): LayoutSettings {
  return withPanel(layout, panel, { width: clampPanelWidth(panel, width) });
}

export function nudgePanelWidth(
  layout: LayoutSettings,
  panel: PanelId,
  delta: number,
): LayoutSettings {
  return resizePanel(layout, panel, layout[panel].width + delta);
}

export function resetPanelWidth(
  layout: LayoutSettings,
  panel: PanelId,
): LayoutSettings {
  return resizePanel(layout, panel, PANEL_LIMITS[panel].default);
}

/** Width a panel occupies right now: its rail when collapsed. */
export function panelWidth(layout: LayoutSettings, panel: PanelId): number {
  return layout[panel].collapsed
    ? COLLAPSED_RAIL_WIDTH
    : layout[panel].width;
}

/** CSS `grid-template-columns` for the app shell. */
export function shellGridColumns(
  layout: LayoutSettings,
  visible: { showSidebar: boolean; showAgents: boolean },
): string {
  const columns: string[] = [];
  if (visible.showSidebar) columns.push(`${panelWidth(layout, "projectsSidebar")}px`);
  if (visible.showAgents) columns.push(`${panelWidth(layout, "agentsColumn")}px`);
  columns.push("1fr");
  return columns.join(" ");
}

/** Single uppercase character that stands for a name on a collapsed rail. */
export function railInitial(name: string): string {
  const first = Array.from(name.trim().replace(/^[^\p{L}\p{N}]+/u, ""))[0];
  return first ? first.toUpperCase() : "?";
}
