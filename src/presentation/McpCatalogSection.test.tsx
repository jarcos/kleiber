import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { McpServerSpec } from "../domain/settings";
import { McpCatalogSection } from "./McpCatalogSection";

function setup(initial: McpServerSpec[] = []) {
  const onRegister = vi.fn();
  const onRemove = vi.fn();
  function Host() {
    const [servers, setServers] = useState(initial);
    return (
      <McpCatalogSection
        servers={servers}
        onRegister={async (server) => {
          await onRegister(server);
          setServers((prev) => [
            ...prev.filter((s) => s.name !== server.name),
            server,
          ]);
        }}
        onRemove={async (name) => {
          await onRemove(name);
          setServers((prev) => prev.filter((s) => s.name !== name));
        }}
      />
    );
  }
  render(<Host />);
  return { onRegister, onRemove, user: userEvent.setup() };
}

const tracker: McpServerSpec = {
  name: "tracker",
  projects: ["Atlas"],
  capabilities: [],
  command: "npx",
  args: ["-y", "tracker-mcp"],
  env_file: null,
  estimated_schema_tokens: 4000,
};

describe("McpCatalogSection", () => {
  it("adds a server from an empty catalog", async () => {
    const { onRegister, user } = setup();
    expect(screen.getByText("No servers in the catalog.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "+ Add server" }));
    expect(screen.getByRole("button", { name: "Save server" })).toBeDisabled();
    await user.type(screen.getByLabelText("Server name"), "tracker");
    await user.type(
      screen.getByLabelText("Projects where it is always on"),
      "Atlas",
    );
    await user.type(screen.getByLabelText("Command"), "npx");
    await user.type(
      screen.getByLabelText("Arguments, one per line"),
      "-y{Enter}tracker-mcp",
    );
    await user.type(screen.getByLabelText("Estimated schema tokens"), "4000");
    await user.click(screen.getByRole("button", { name: "Save server" }));
    expect(onRegister).toHaveBeenCalledWith(tracker);
    expect(await screen.findByText("Always on in Atlas")).toBeInTheDocument();
    expect(screen.queryByLabelText("Server name")).not.toBeInTheDocument();
  });

  it("edits without renaming and keeps the form open when saving fails", async () => {
    const { onRegister, user } = setup([tracker]);
    onRegister.mockRejectedValueOnce("args need a command");
    await user.click(screen.getByRole("button", { name: "Edit tracker" }));
    expect(screen.getByLabelText("Server name")).toBeDisabled();
    await user.clear(screen.getByLabelText("Command"));
    await user.click(screen.getByRole("button", { name: "Save server" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "args need a command",
    );
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByText("npx -y tracker-mcp")).toBeInTheDocument();
  });

  it("refuses to overwrite an existing server by adding it again", async () => {
    const { onRegister, user } = setup([tracker]);
    await user.click(screen.getByRole("button", { name: "+ Add server" }));
    await user.type(screen.getByLabelText("Server name"), "Tracker");
    await user.click(screen.getByRole("button", { name: "Save server" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/already exists/);
    expect(onRegister).not.toHaveBeenCalled();
  });

  it("removes a server only after a confirmation", async () => {
    const { onRemove, user } = setup([tracker]);
    await user.click(screen.getByRole("button", { name: "Remove tracker" }));
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(onRemove).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Remove tracker" }));
    await user.click(screen.getByRole("button", { name: "Confirm removal" }));
    expect(onRemove).toHaveBeenCalledWith("tracker");
    expect(
      await screen.findByText("No servers in the catalog."),
    ).toBeInTheDocument();
  });
});
