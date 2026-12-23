import type { McpServerSpec } from "./settings";

/** Text fields of the MCP server form, exactly as typed. */
export interface McpServerForm {
  name: string;
  projects: string;
  capabilities: string;
  command: string;
  /** One argument per line, so arguments may contain spaces and commas. */
  args: string;
  envFile: string;
  schemaTokens: string;
}

export const EMPTY_MCP_FORM: McpServerForm = {
  name: "",
  projects: "",
  capabilities: "",
  command: "",
  args: "",
  envFile: "",
  schemaTokens: "",
};

export function formFromServer(server: McpServerSpec): McpServerForm {
  return {
    name: server.name,
    projects: (server.projects ?? []).join(", "),
    capabilities: server.capabilities.join(", "),
    command: server.command ?? "",
    args: (server.args ?? []).join("\n"),
    envFile: server.env_file ?? "",
    schemaTokens: server.estimated_schema_tokens
      ? String(server.estimated_schema_tokens)
      : "",
  };
}

function splitList(text: string): string[] {
  return text
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

/** The backend validates the entry; this only turns the typed text into its shape. */
export function serverFromForm(form: McpServerForm): McpServerSpec {
  const tokens = Number.parseInt(form.schemaTokens, 10);
  return {
    name: form.name.trim(),
    projects: splitList(form.projects),
    capabilities: splitList(form.capabilities),
    command: form.command.trim() || null,
    args: form.args.split("\n").filter((line) => line.trim() !== ""),
    env_file: form.envFile.trim() || null,
    estimated_schema_tokens: Number.isFinite(tokens) ? Math.max(0, tokens) : 0,
  };
}

/** When a session gets this server. Mirrors the selection rules in `domain/mcp.rs`. */
export function describeMcpActivation(server: McpServerSpec): string {
  const projects = server.projects ?? [];
  if (projects.length > 0) return `Always on in ${projects.join(", ")}`;
  if (server.capabilities.length > 0) {
    return `On request: ${server.capabilities.join(", ")}`;
  }
  return "Never selected: add a project or a capability";
}
