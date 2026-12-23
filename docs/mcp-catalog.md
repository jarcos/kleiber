# MCP Catalog Schema & Project-Scoped Selection

Kleiber selects **0 catalog entries** by default unless a project matches or a task requests a capability. The selection recorded in `sessions.allowed_mcps_json` describes the launch plan. Actual tool availability depends on the CLI. See the [operator instructions](./user-manual.md#select-mcp-tools).

All user-specific MCP definitions live outside Git in `~/.kleiber/config.json` under the top-level `"mcpCatalog"` key.

---

## Complete Catalog Schema

Each entry in `"mcpCatalog"` is a JSON object with the following fields:

| Field | JSON Type | Required | Default | Description |
|---|---|---|---|---|
| `name` | `string` | **Yes** | — | Unique server identifier (trimmed, case-insensitive uniqueness, no control characters). Used as the key under `"mcpServers"` and recorded in `sessions.allowed_mcps_json`. |
| `capabilities` | `string[]` | No | `[]` | Capability tags (e.g. `["design", "ui"]`) matched when the operator requests capabilities on a task launch. Ignored as a global trigger when `projects` is non-empty. |
| `estimated_schema_tokens` | `number` (`u32`) | No | `0` | Approximate prompt token cost of the server's tool schemas. Added to `estimated_tokens_saved` whenever the server is omitted. Accepts `estimatedSchemaTokens` as a deserialization alias. |
| `projects` | `string[]` | No | `[]` | Project IDs or display names (trimmed, case-insensitive) where this server is **always enabled** for sessions. When non-empty, only matching projects receive this server; all other projects omit it and keep its token savings. |
| `command` | `string \| null` | No | `null` | Stdio executable used to spawn the MCP server (e.g. `"npx"`, `"uvx"`, `"~/.local/bin/uvx"`). Leading `~/` is expanded at launch time. Required whenever `args` or `env_file` is set. |
| `args` | `string[]` | No | `[]` | Command-line arguments passed verbatim to `command` (leading `~/` is expanded). |
| `env_file` | `string \| null` | No | `null` | Path to a local `.env` file loaded into the MCP server's environment at launch time. Leading `~/` is expanded. Accepts `envFile` as a deserialization alias. |

### Validation Rules

- `name` must be non-empty and free of control characters.
- Server names in `mcpCatalog` must be unique (case-insensitive).
- `args` and `env_file` require a non-empty `command`.
- `command` and `env_file` must not contain control characters.

---

## Selection Rules

1. **Project-scoped entries (`projects` is non-empty)**:
   - Automatically selected for every session (Conductor, Orchestrator, God Mode, Failover, Resume) whose project `id` or `name` matches any entry in `projects` (trimmed, case-insensitive).
   - Never selected for other projects, even if those projects pass matching `required_capabilities`. The savings estimate includes the omitted server.
2. **Capability-triggered entries (`projects` is empty)**:
   - Selected only when the launch explicitly requests one of the server's `capabilities` (trimmed, case-insensitive).
   - Omitted when `required_capabilities` is empty.
3. **Strict Claude MCP Config Generation**:
   - When 0 servers are selected, Kleiber writes `{"mcpServers":{}}` and passes `--strict-mcp-config --mcp-config <path>`.
   - When one or more runnable servers (`command` set) are selected, Kleiber writes only those selected server definitions into `"mcpServers"` and passes `--strict-mcp-config --mcp-config <path>`, preventing unrelated global MCP servers from loading.
   - If only metadata entries without a command are selected, the Claude adapter omits both strict flags. Use runnable definitions when isolation matters.
4. **Codex**. Codex merges command-line tables into its own configuration, so an empty table disables nothing. Kleiber reads the server names in `$CODEX_HOME/config.toml` and the project's `.codex/config.toml`, turns off each unselected one with `enabled=false`, and adds the selected runnable definitions, all through `-c mcp_servers={…}`. A metadata-only selection keeps the Codex server of the same name on. Servers that Codex plugins provide are not covered.
5. **Antigravity (agy)**. agy has no per-session switch for MCP servers, so its sessions load the servers enabled in agy's own configuration whatever the catalog selects. Manage them with `agy mcp enable|disable`.
6. **Previews write nothing**. The Claude config file is written when a session launches. When Kleiber starts, it deletes the generated files of sessions that are no longer running.

---

## Secret Hygiene (`env_file`)

- Kleiber **never** reads or copies the contents of `env_file` into the repository, SQLite, `.jsonl` logs, command previews, or the generated temp JSON (`~/.kleiber/tmp-mcp/mcp-<session_id>.json`).
- Only the expanded **path** to `env_file` is referenced in the generated stdio wrapper, which loads `KEY=VALUE` lines (supporting `#` comments, blank lines, optional `export ` prefix, and single/double quotes without shell-evaluating values) right before `exec`ing `command`.
- Store `.env` files outside Git with restrictive permissions (`chmod 600`).

---

## Persistence & Registration

You can manage `mcpCatalog` in three supported ways:

1. **Settings → MCP servers** adds, edits and removes entries. Each change is saved at once.
2. **Directly in `~/.kleiber/config.json`** — edit the `"mcpCatalog"` array and restart Kleiber.
3. **Programmatically via Tauri commands** — `cmd_get_mcp_catalog`, `cmd_register_mcp_server`, `cmd_remove_mcp_server`, and `cmd_save_mcp_catalog` validate entries against domain invariants and save them to `~/.kleiber/config.json`.

Registered entries survive Kleiber restarts and config rewrites (including Settings, Appearance, Layout, and God Mode limit saves).

---

## Example `~/.kleiber/config.json` Snippet

```json
{
  "mcpCatalog": [
    {
      "name": "design-canvas",
      "capabilities": ["design", "ui"],
      "estimated_schema_tokens": 14000
    },
    {
      "name": "issue-tracker",
      "capabilities": ["tracker"],
      "estimated_schema_tokens": 12000,
      "projects": ["example-backoffice"],
      "command": "~/.local/bin/uvx",
      "args": ["mcp-tracker"],
      "env_file": "~/.config/kleiber/issue-tracker.env"
    }
  ]
}
```
