import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import {
  DEFAULT_APPEARANCE,
  type AppearanceSettings,
  type FontFamily,
} from "../domain/appearance";
import { AppearanceSection } from "./AppearanceSection";

const FONTS: FontFamily[] = [
  { family: "Avenir", monospaced: false },
  { family: "Menlo", monospaced: true },
  { family: "Monaco", monospaced: true },
];

function setup(
  initial: AppearanceSettings = DEFAULT_APPEARANCE,
  listFonts = vi.fn().mockResolvedValue(FONTS),
) {
  const onChange = vi.fn();
  function Harness() {
    const [appearance, setAppearance] = useState(initial);
    return (
      <form onSubmit={() => onChange("submitted")}>
        <AppearanceSection
          appearance={appearance}
          effectiveTheme="dark"
          onListFonts={listFonts}
          onChange={(next) => {
            onChange(next);
            setAppearance(next);
          }}
        />
      </form>
    );
  }
  render(<Harness />);
  const last = () => onChange.mock.lastCall![0] as AppearanceSettings;
  const picker = (name: string) =>
    within(screen.getByRole("listbox", { name }));
  return { onChange, last, picker, user: userEvent.setup() };
}

describe("AppearanceSection", () => {
  it("lists installed fonts, monospaced only for the terminal by default", async () => {
    const t = setup();
    const ui = t.picker("UI font");
    expect(await ui.findByRole("option", { name: "Avenir" })).toBeVisible();
    const terminal = t.picker("Terminal font");
    expect(terminal.getByRole("option", { name: "Menlo" })).toBeVisible();
    expect(terminal.queryByRole("option", { name: "Avenir" })).toBeNull();

    await t.user.click(screen.getByLabelText("Show all fonts"));
    expect(terminal.getByRole("option", { name: "Avenir" })).toBeVisible();
  });

  it("searches and selects fonts without submitting the settings form", async () => {
    const t = setup();
    const terminal = t.picker("Terminal font");
    await terminal.findByRole("option", { name: "Menlo" });

    await t.user.type(
      screen.getByLabelText("Search terminal font"),
      "mona{Enter}",
    );
    expect(terminal.queryByRole("option", { name: "Menlo" })).toBeNull();
    expect(t.onChange).not.toHaveBeenCalled();

    await t.user.click(terminal.getByRole("option", { name: "Monaco" }));
    expect(t.last().terminal.fontFamily).toBe("Monaco");
    expect(
      terminal.getByRole("option", { name: "Monaco" }),
    ).toHaveAttribute("aria-selected", "true");

    await t.user.click(terminal.getByRole("option", { name: /^Default/ }));
    expect(t.last().terminal.fontFamily).toBeNull();

    await t.user.click(t.picker("UI font").getByRole("option", { name: "Avenir" }));
    expect(t.last().ui.fontFamily).toBe("Avenir");
  });

  it("changes sizes, theme mode, accent color, and terminal preset", async () => {
    const t = setup();
    fireEvent.change(screen.getByLabelText("UI font size"), {
      target: { value: "15" },
    });
    expect(t.last().ui.fontSize).toBe(15);
    fireEvent.change(screen.getByLabelText("Terminal font size"), {
      target: { value: "16" },
    });
    expect(t.last().terminal.fontSize).toBe(16);
    fireEvent.change(screen.getByLabelText("Line height"), {
      target: { value: "1.5" },
    });
    expect(t.last().terminal.lineHeight).toBe(1.5);

    await t.user.click(screen.getByRole("button", { name: "Light" }));
    expect(t.last().ui.themeMode).toBe("light");
    await t.user.click(screen.getByRole("button", { name: "Purple accent" }));
    expect(t.last().ui.accentColor).toBe("#7c3aed");
    fireEvent.change(screen.getByLabelText("Custom accent color"), {
      target: { value: "#123456" },
    });
    expect(t.last().ui.accentColor).toBe("#123456");
    await t.user.click(screen.getByRole("button", { name: "Default accent" }));
    expect(t.last().ui.accentColor).toBeNull();

    await t.user.selectOptions(
      screen.getByLabelText("Terminal color preset"),
      "dracula",
    );
    expect(t.last().terminal.colorPreset).toBe("dracula");
  });

  it("previews the terminal look live", async () => {
    const t = setup();
    const preview = screen.getByTestId("terminal-preview");
    expect(preview).toHaveStyle({ fontSize: "12px", background: "#151515" });
    await t.user.selectOptions(
      screen.getByLabelText("Terminal color preset"),
      "dracula",
    );
    expect(preview).toHaveStyle({ background: "#282a36" });
  });

  it("resets everything to the defaults", async () => {
    const t = setup({
      ui: { ...DEFAULT_APPEARANCE.ui, fontSize: 16, accentColor: "#123456" },
      terminal: { ...DEFAULT_APPEARANCE.terminal, colorPreset: "gruvbox" },
    });
    await t.user.click(
      screen.getByRole("button", { name: "Reset to defaults" }),
    );
    expect(t.last()).toEqual(DEFAULT_APPEARANCE);
  });

  it("explains an uninstalled selection", async () => {
    setup({
      ...DEFAULT_APPEARANCE,
      terminal: { ...DEFAULT_APPEARANCE.terminal, fontFamily: "Gone Mono" },
    });
    expect(
      await screen.findByText("Gone Mono is not installed; using the default."),
    ).toBeInTheDocument();
  });

  it("stays usable when fonts cannot be listed", async () => {
    const t = setup(
      DEFAULT_APPEARANCE,
      vi.fn().mockRejectedValue(new Error("boom")),
    );
    await waitFor(() =>
      expect(
        screen.getByText("Could not list the installed fonts."),
      ).toBeInTheDocument(),
    );
    expect(t.picker("UI font").getAllByRole("option")).toHaveLength(1);
  });
});
