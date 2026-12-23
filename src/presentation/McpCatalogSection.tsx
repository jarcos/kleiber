import { useState } from "react";
import { extractErrorMessage } from "../domain/session";
import {
  describeMcpActivation,
  EMPTY_MCP_FORM,
  formFromServer,
  serverFromForm,
  type McpServerForm,
} from "../domain/mcpCatalog";
import type { McpServerSpec } from "../domain/settings";

interface Props {
  servers: McpServerSpec[];
  /** Adds the server, or replaces the one with the same name. */
  onRegister: (server: McpServerSpec) => Promise<void>;
  onRemove: (name: string) => Promise<void>;
}

const BUTTON =
  "rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-ui-11 text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-50";
const INPUT =
  "rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-primary)] disabled:opacity-60";

const FIELDS: {
  key: keyof McpServerForm;
  label: string;
  placeholder: string;
  multiline?: boolean;
}[] = [
  { key: "name", label: "Server name", placeholder: "issue-tracker" },
  {
    key: "projects",
    label: "Projects where it is always on",
    placeholder: "Project names or IDs, separated by commas",
  },
  {
    key: "capabilities",
    label: "Capabilities that request it",
    placeholder: "design, browser (used only without projects)",
  },
  { key: "command", label: "Command", placeholder: "npx" },
  {
    key: "args",
    label: "Arguments, one per line",
    placeholder: "-y",
    multiline: true,
  },
  {
    key: "envFile",
    label: "Environment file",
    placeholder: "~/.config/tracker.env (only its path is stored)",
  },
  {
    key: "schemaTokens",
    label: "Estimated schema tokens",
    placeholder: "4000",
  },
];

export function McpCatalogSection({ servers, onRegister, onRemove }: Props) {
  const [form, setForm] = useState<McpServerForm | null>(null);
  /** Name of the entry being edited; null while adding a new one. */
  const [editing, setEditing] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function run(action: () => Promise<void>, done: () => void) {
    setBusy(true);
    setError(null);
    try {
      await action();
      done();
    } catch (err: unknown) {
      setError(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  function open(server: McpServerSpec | null) {
    setEditing(server?.name ?? null);
    setForm(server ? formFromServer(server) : EMPTY_MCP_FORM);
    setError(null);
  }

  async function save(current: McpServerForm) {
    const server = serverFromForm(current);
    const taken = servers.some(
      (s) => s.name.toLowerCase() === server.name.toLowerCase(),
    );
    if (editing === null && taken) {
      setError(`"${server.name}" already exists. Edit it instead.`);
      return;
    }
    await run(
      () => onRegister(server),
      () => setForm(null),
    );
  }

  return (
    <section
      className="space-y-3 text-ui-12 text-[var(--ink-primary)]"
      aria-busy={busy}
    >
      <h3 className="font-medium">MCP servers</h3>
      <p className="text-[var(--ink-muted)]">
        Sessions load only the servers their project or task needs. Changes here
        are saved at once and apply to new Claude Code and Codex sessions.
        Antigravity always uses the servers enabled in its own configuration.
      </p>

      {servers.length === 0 ? (
        <p className="text-[var(--ink-muted)]">No servers in the catalog.</p>
      ) : (
        <ul className="space-y-2" aria-label="MCP servers">
          {servers.map((server) => (
            <li
              key={server.name}
              className="flex flex-wrap items-center justify-between gap-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2"
            >
              <div className="min-w-0">
                <p className="font-medium">{server.name}</p>
                <p className="text-ui-11 text-[var(--ink-muted)]">
                  {describeMcpActivation(server)}
                </p>
                <p className="kleiber-mono truncate text-ui-11 text-[var(--ink-muted)]">
                  {server.command
                    ? [server.command, ...(server.args ?? [])].join(" ")
                    : "No command: uses the CLI's own server of this name"}
                </p>
              </div>
              <div className="flex gap-1.5">
                {confirming === server.name ? (
                  <>
                    <button
                      type="button"
                      className={BUTTON}
                      disabled={busy}
                      onClick={() =>
                        void run(
                          () => onRemove(server.name),
                          () => {
                            setConfirming(null);
                            if (editing === server.name) setForm(null);
                          },
                        )
                      }
                    >
                      Confirm removal
                    </button>
                    <button
                      type="button"
                      className={BUTTON}
                      onClick={() => setConfirming(null)}
                    >
                      Keep
                    </button>
                  </>
                ) : (
                  <>
                    <button
                      type="button"
                      className={BUTTON}
                      aria-label={`Edit ${server.name}`}
                      onClick={() => open(server)}
                    >
                      Edit
                    </button>
                    <button
                      type="button"
                      className={BUTTON}
                      aria-label={`Remove ${server.name}`}
                      onClick={() => setConfirming(server.name)}
                    >
                      Remove
                    </button>
                  </>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}

      {error && (
        <p role="alert" className="text-[var(--red)]">
          {error}
        </p>
      )}

      {form ? (
        <div
          role="group"
          aria-label={editing ? `Edit ${editing}` : "New MCP server"}
          className="space-y-2 rounded-[8px] border border-[var(--border)] p-3"
        >
          {FIELDS.map(({ key, label, placeholder, multiline }) => {
            const shared = {
              value: form[key],
              placeholder,
              disabled: busy || (key === "name" && editing !== null),
              className: INPUT,
            };
            const change = (value: string) => setForm({ ...form, [key]: value });
            return (
              <label key={key} className="flex flex-col gap-1">
                <span className="text-ui-11 text-[var(--ink-muted)]">
                  {label}
                </span>
                {multiline ? (
                  <textarea
                    {...shared}
                    rows={3}
                    onChange={(e) => change(e.target.value)}
                  />
                ) : (
                  <input
                    {...shared}
                    type="text"
                    onChange={(e) => change(e.target.value)}
                  />
                )}
              </label>
            );
          })}
          <div className="flex gap-2">
            <button
              type="button"
              disabled={busy || !form.name.trim()}
              onClick={() => void save(form)}
              className="rounded-[5px] bg-[var(--btn-primary-bg)] px-2.5 py-1 text-ui-11 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-50"
            >
              Save server
            </button>
            <button
              type="button"
              className={BUTTON}
              disabled={busy}
              onClick={() => {
                setForm(null);
                setError(null);
              }}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : (
        <button type="button" className={BUTTON} onClick={() => open(null)}>
          + Add server
        </button>
      )}
    </section>
  );
}
