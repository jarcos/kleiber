import { describe, expect, it } from "vitest";
import {
  describeMcpActivation,
  EMPTY_MCP_FORM,
  formFromServer,
  serverFromForm,
} from "./mcpCatalog";

describe("MCP catalog form", () => {
  it("round-trips a server through the form", () => {
    const server = {
      name: "tracker",
      projects: ["Atlas", "Demo"],
      capabilities: ["issues"],
      command: "npx",
      args: ["-y", "a value, with spaces"],
      env_file: "~/.config/tracker.env",
      estimated_schema_tokens: 4000,
    };
    expect(serverFromForm(formFromServer(server))).toEqual(server);
  });

  it("cleans optional fields and invalid token counts", () => {
    expect(
      serverFromForm({
        ...EMPTY_MCP_FORM,
        name: " design ",
        capabilities: "ui, , design",
        schemaTokens: "-5",
      }),
    ).toEqual({
      name: "design",
      projects: [],
      capabilities: ["ui", "design"],
      command: null,
      args: [],
      env_file: null,
      estimated_schema_tokens: 0,
    });
    expect(
      serverFromForm({ ...EMPTY_MCP_FORM, schemaTokens: "many" })
        .estimated_schema_tokens,
    ).toBe(0);
  });

  it("explains when a server is used", () => {
    const server = serverFromForm({ ...EMPTY_MCP_FORM, name: "x" });
    expect(describeMcpActivation(server)).toMatch(/Never selected/);
    expect(describeMcpActivation({ ...server, capabilities: ["ui"] })).toBe(
      "On request: ui",
    );
    expect(
      describeMcpActivation({ ...server, capabilities: ["ui"], projects: ["Atlas"] }),
    ).toBe("Always on in Atlas");
  });
});
