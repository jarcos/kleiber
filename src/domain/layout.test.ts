import { describe, expect, it } from "vitest";
import {
  COLLAPSED_RAIL_WIDTH,
  DEFAULT_LAYOUT,
  PANEL_LIMITS,
  clampPanelWidth,
  nudgePanelWidth,
  normalizeLayout,
  panelWidth,
  railInitial,
  resetPanelWidth,
  resizePanel,
  setCollapsed,
  shellGridColumns,
  toggleCollapsed,
} from "./layout";

describe("normalizeLayout", () => {
  it("falls back to defaults for missing or corrupt values", () => {
    for (const junk of [undefined, null, 3, "x", [], { projectsSidebar: 7 }]) {
      expect(normalizeLayout(junk)).toEqual(DEFAULT_LAYOUT);
    }
  });

  it("repairs each field on its own", () => {
    const layout = normalizeLayout({
      projectsSidebar: { collapsed: true, width: 99999 },
      agentsColumn: { collapsed: "yes", width: "wide" },
    });
    expect(layout.projectsSidebar).toEqual({
      collapsed: true,
      width: PANEL_LIMITS.projectsSidebar.max,
    });
    expect(layout.agentsColumn).toEqual({
      collapsed: false,
      width: PANEL_LIMITS.agentsColumn.default,
    });
  });

  it("rounds, clamps and rejects non-finite widths", () => {
    const agents = (width: unknown) =>
      normalizeLayout({ agentsColumn: { width } }).agentsColumn.width;
    expect(agents(300.6)).toBe(301);
    expect(agents(-4)).toBe(PANEL_LIMITS.agentsColumn.min);
    expect(agents(Number.NaN)).toBe(PANEL_LIMITS.agentsColumn.default);
    expect(agents(Infinity)).toBe(PANEL_LIMITS.agentsColumn.default);
  });
});

describe("layout transitions", () => {
  it("clamps widths to the panel limits", () => {
    expect(clampPanelWidth("projectsSidebar", 1)).toBe(180);
    expect(clampPanelWidth("projectsSidebar", 1000)).toBe(420);
    expect(clampPanelWidth("agentsColumn", 400.4)).toBe(400);
  });

  it("toggles and sets the collapsed flag per panel, independently", () => {
    const collapsed = toggleCollapsed(DEFAULT_LAYOUT, "projectsSidebar");
    expect(collapsed.projectsSidebar.collapsed).toBe(true);
    expect(collapsed.agentsColumn.collapsed).toBe(false);
    expect(toggleCollapsed(collapsed, "projectsSidebar")).toEqual(
      DEFAULT_LAYOUT,
    );
    expect(
      setCollapsed(DEFAULT_LAYOUT, "agentsColumn", true).agentsColumn.collapsed,
    ).toBe(true);
  });

  it("resizes with clamping and keeps the collapsed flag", () => {
    const collapsed = toggleCollapsed(DEFAULT_LAYOUT, "agentsColumn");
    const resized = resizePanel(collapsed, "agentsColumn", 9999);
    expect(resized.agentsColumn).toEqual({ collapsed: true, width: 560 });
  });

  it("nudges by a step and resets to the default", () => {
    const wider = nudgePanelWidth(DEFAULT_LAYOUT, "projectsSidebar", 16);
    expect(wider.projectsSidebar.width).toBe(264);
    expect(nudgePanelWidth(wider, "projectsSidebar", -1000)).toMatchObject({
      projectsSidebar: { width: 180 },
    });
    expect(resetPanelWidth(wider, "projectsSidebar")).toEqual(DEFAULT_LAYOUT);
  });

  it("reports the width a panel currently occupies", () => {
    expect(panelWidth(DEFAULT_LAYOUT, "projectsSidebar")).toBe(248);
    expect(
      panelWidth(toggleCollapsed(DEFAULT_LAYOUT, "projectsSidebar"), "projectsSidebar"),
    ).toBe(COLLAPSED_RAIL_WIDTH);
  });
});

describe("shellGridColumns", () => {
  const both = { showSidebar: true, showAgents: true };

  it("lays out sidebar, agents and stage", () => {
    expect(shellGridColumns(DEFAULT_LAYOUT, both)).toBe("248px 320px 1fr");
  });

  it("uses the rail width for collapsed panels", () => {
    const layout = toggleCollapsed(
      toggleCollapsed(DEFAULT_LAYOUT, "projectsSidebar"),
      "agentsColumn",
    );
    expect(shellGridColumns(layout, both)).toBe(
      `${COLLAPSED_RAIL_WIDTH}px ${COLLAPSED_RAIL_WIDTH}px 1fr`,
    );
  });

  it("omits hidden panels", () => {
    expect(
      shellGridColumns(DEFAULT_LAYOUT, { showSidebar: true, showAgents: false }),
    ).toBe("248px 1fr");
    expect(
      shellGridColumns(DEFAULT_LAYOUT, { showSidebar: false, showAgents: true }),
    ).toBe("320px 1fr");
    expect(
      shellGridColumns(DEFAULT_LAYOUT, { showSidebar: false, showAgents: false }),
    ).toBe("1fr");
  });
});

describe("railInitial", () => {
  it("uses the first letter or digit, uppercased", () => {
    expect(railInitial("kleiber")).toBe("K");
    expect(railInitial("  ¿ñandú")).toBe("Ñ");
    expect(railInitial("-9 lives")).toBe("9");
    expect(railInitial("😀 fun")).toBe("F");
  });

  it("falls back to a question mark for empty names", () => {
    expect(railInitial("")).toBe("?");
    expect(railInitial("  --- ")).toBe("?");
  });
});
