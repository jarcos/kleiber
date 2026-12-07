# MEMORY.md — Living Project Memory (L0)

> Short index of Kleiber's current state. Keep concise (≤ 80 lines) so any agent starts from 0 with accurate context and minimal tokens.

## Current State

- **Completed**: **Phase 0** (Tauri v2 + Rust + React 19 + Tailwind scaffold, public MIT repo `jarcos/kleiber`, CI, `.puerta`) and **Phase 1** (SQLite portfolio & unified Kanban in `~/.kleiber/kleiber.db`, Git + non-code projects, one-shot `FEATURES.json` / Markdown importers, L0 `MEMORY.md` editor, `kanban.md` exporter).
- **Next**: **Phase 2** — Dual session engine (Conductor `xterm.js` + `tmux` and Orchestrator `stream-json`), Claude Pro (`CLAUDE_CONFIG_DIR`) & Antigravity (`agy`) CLI adapters behind an ACP-ready port, fresh-context Context Pack builder, Zero-Bloat MCP selector, and optional `rtk` integration.
- **Main branch**: `main` (direct commits gated by `.puerta` + CI).

## Active Decisions

- **D1 — Naming & Language**: Named **Kleiber** (`Kleiber.app`) after Carlos Kleiber. All repository documentation, commits, and future code/UI are in **English** for open-source accessibility.
- **D2 — Open Source First (MIT)**: Public repo `jarcos/kleiber`; all personal paths, exclusions, databases, and logs live outside Git in `~/.kleiber/`, enforced by `herramientas/comprobar-fugas.sh`.
- **D3 — Source of Truth**: Local SQLite (`~/.kleiber/kleiber.db`) + append-only `.jsonl` session logs (`~/.kleiber/logs/`) + live Markdown export (`MEMORY.md`, `kanban.md`).
- **D4 — Provider-Agnostic Architecture**: Extensible provider registry behind a narrow ACP-ready runner port so any subscription, CLI, API, or local model (Claude Code, Antigravity `agy`, Codex/ChatGPT, OpenRouter, OpenCode, ACP) can plug in without modifying domain logic. Reference adapters implemented first: **Claude Code** and **Antigravity (`agy`)**.
- **D5 — Dual Mode**: Interactive Conductor (`xterm.js` + `tmux`) and bounded autonomous Orchestrator (`stream-json` + `.puerta` verification).

## Pointers

- Engineering contract: [`AGENTS.md`](./AGENTS.md)
- Public overview & quickstart: [`README.md`](./README.md)
- Sample local config: [`ejemplo-configuracion.json`](./ejemplo-configuracion.json)
- Verification gate: [`.puerta`](./.puerta) and [`herramientas/puerta.sh`](./herramientas/puerta.sh)
