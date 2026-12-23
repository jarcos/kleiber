import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_APPEARANCE } from "../domain/appearance";
import type { AppSettings } from "../domain/settings";
import { SettingsModal } from "./SettingsModal";

const settings: AppSettings = {
  dataDir: "~/.kleiber",
  theme: "dark",
  preferredTerminal: "auto",
  maxPrioritizedProjects: 3,
  providers: [],
  providerRuntime: [],
  mcpCatalog: [],
  useRtk: true,
  ntfyTopic: null,
  ntfyServer: "https://ntfy.sh",
  terminalPermissionMode: "ask",
};

function setup() {
  const onSave = vi.fn().mockResolvedValue(undefined);
  const noop = vi.fn().mockResolvedValue(undefined);
  const subscribe = async () => () => {};
  render(
    <SettingsModal
      settings={settings}
      appearance={DEFAULT_APPEARANCE}
      onChangeAppearance={vi.fn()}
      onListFonts={vi.fn().mockResolvedValue([])}
      quotas={[]}
      readiness={[]}
      appVersion="9.8.7"
      updateInfo={null}
      installingUpdate={false}
      effectiveTheme="dark"
      onSave={onSave}
      onCalibrateQuota={noop}
      onRecheckReadiness={noop}
      onCheckUpdate={noop}
      onInstallUpdate={noop}
      onPtyAttachSignin={vi.fn().mockResolvedValue("signin")}
      onPtyWrite={noop}
      onPtyResize={noop}
      onPtyDetach={noop}
      onOpenUrl={noop}
      onCopyText={noop}
      onPtySubscribeData={subscribe}
      onPtySubscribeExit={subscribe}
      onSubscribeFileDrop={subscribe}
      onRegisterMcpServer={noop}
      onRemoveMcpServer={noop}
      onPreviewConventions={vi.fn().mockResolvedValue([])}
      onRefreshConventions={vi.fn().mockResolvedValue([])}
      onClose={vi.fn()}
    />,
  );
  const tab = (name: string) => screen.getByRole("tab", { name });
  const panel = () => screen.getByRole("tabpanel");
  return { onSave, tab, panel, user: userEvent.setup() };
}

describe("SettingsModal tabs", () => {
  it("lists the sections vertically and starts on General", () => {
    const t = setup();
    expect(screen.getByRole("tablist")).toHaveAttribute(
      "aria-orientation",
      "vertical",
    );
    expect(screen.getAllByRole("tab").map((el) => el.textContent)).toEqual([
      "General",
      "Appearance",
      "Providers",
      "MCP servers",
      "Conventions",
      "Updates",
    ]);
    expect(t.tab("General")).toHaveAttribute("aria-selected", "true");
    expect(t.panel()).toHaveAccessibleName("General");
    expect(screen.getByLabelText("Preferred external terminal")).toBeVisible();
    expect(screen.getByLabelText("UI font size")).not.toBeVisible();
  });

  it.each([
    ["Appearance", "Reset to defaults"],
    ["Providers", "+ Connect Provider"],
    ["MCP servers", "+ Add server"],
    ["Conventions", "Preview refresh"],
    ["Updates", "Check for Updates"],
  ])("shows only the %s section when selected", async (name, control) => {
    const t = setup();
    await t.user.click(t.tab(name));
    expect(t.panel()).toHaveAccessibleName(name);
    expect(screen.getByRole("button", { name: control })).toBeVisible();
    expect(
      screen.getByLabelText("Preferred external terminal"),
    ).not.toBeVisible();
    expect(screen.getByRole("button", { name: "Save Settings" })).toBeVisible();
  });

  it("moves between tabs with the arrow keys", async () => {
    const t = setup();
    await t.user.click(t.tab("General"));
    await t.user.keyboard("{ArrowDown}");
    expect(t.tab("Appearance")).toHaveFocus();
    expect(t.tab("Appearance")).toHaveAttribute("aria-selected", "true");
    await t.user.keyboard("{ArrowUp}{ArrowUp}");
    expect(t.tab("Updates")).toHaveFocus();
    await t.user.keyboard("{ArrowDown}x");
    expect(t.tab("General")).toHaveAttribute("aria-selected", "true");
  });

  it("keeps unsaved edits while switching tabs", async () => {
    const t = setup();
    await t.user.selectOptions(
      screen.getByLabelText("Preferred external terminal"),
      "warp",
    );
    await t.user.type(
      screen.getByLabelText("Default workspaces folder"),
      "~/Sites",
    );
    await t.user.click(t.tab("Updates"));
    await t.user.click(screen.getByRole("button", { name: "Save Settings" }));
    expect(t.onSave).toHaveBeenCalledWith(
      expect.objectContaining({
        preferredTerminal: "warp",
        defaultWorkspacesDir: "~/Sites",
      }),
    );
  });
});

describe("App updates", () => {
  it("shows the version of the running app before any update check", async () => {
    const t = setup();
    await t.user.click(t.tab("Updates"));
    expect(screen.getByText(/Running Kleiber v9\.8\.7/)).toBeInTheDocument();
  });
});

describe("Default terminal permission mode", () => {
  const select = () =>
    screen.getByRole("combobox", {
      name: "Default terminal permission mode",
    });

  it("offers the three modes and starts on the saved one", () => {
    setup();
    expect(select()).toHaveValue("ask");
    expect(
      within(select())
        .getAllByRole("option")
        .map((option) => option.getAttribute("value")),
    ).toEqual(["ask", "auto", "skip"]);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("warns only while skip is selected and saves the choice", async () => {
    const t = setup();
    await t.user.selectOptions(select(), "auto");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await t.user.selectOptions(select(), "skip");
    expect(screen.getByRole("alert")).toHaveTextContent(
      /run commands and change files without confirmation/i,
    );
    expect(screen.getByRole("alert")).toHaveTextContent(
      /Codex also runs without its sandbox/,
    );
    expect(
      screen.getByText(/new Claude Code, agy and Codex agent terminals/),
    ).toBeInTheDocument();
    await t.user.click(screen.getByRole("button", { name: "Save Settings" }));
    expect(t.onSave).toHaveBeenCalledWith(
      expect.objectContaining({ terminalPermissionMode: "skip" }),
    );
  });
});
