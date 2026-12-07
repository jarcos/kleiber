# MEMORY.md — Living Project Memory (L0)

> Short index of Kleiber's current state. Keep concise (≤ 80 lines) so any agent starts from 0 with accurate context and minimal tokens.

## Current State

- **Completed**: **Phase 0** (Tauri v2 + Rust + React 19 + Tailwind scaffold, public MIT repo `jarcos/kleiber`, CI, `.gate`), **Phase 1** (SQLite portfolio & unified Kanban in `~/.kleiber/kleiber.db`, Git + non-code projects, one-shot `FEATURES.json` / Markdown importers, L0 `MEMORY.md` editor, `kanban.md` exporter), **Phase 2** (provider-agnostic `AgentRunnerRegistry` with `ClaudeCliAdapter` + `AgyCliAdapter` reference adapters, fresh-context `ContextPackBuilder`, `ZeroBloatMcpSelector`, `rtk` integration, append-only `.jsonl` session logs, Conductor `tmux` / Orchestrator `stream-json` modes, Smart Launcher modal, and Sessions inspector), and **Phase 3** (live multi-provider quota balancing in SQLite, automatic failover with Git-auditable `docs/handoffs/` Markdown handoff, post-session `.gate` verification with automatic `MEMORY.md` updates, macOS Menu Bar tray, and `⌘K` Command Palette).
- **Next**: **Phase 4** — Background autonomous orchestrator queue, execution telemetry per model/module, human-approved improvement proposals for routing rules and skills, `ntfy` mobile notifications, and portable `SKILL.md` sync.
- **Main branch**: `main` (direct commits gated by `.gate` + CI).

## Active Decisions

- **D1 — Naming & Language**: Named **Kleiber** (`Kleiber.app`) after Carlos Kleiber. All repository documentation, commits, and future code/UI are in **English** for open-source accessibility.
- **D2 — Open Source First (MIT)**: Public repo `jarcos/kleiber`; all personal paths, exclusions, databases, and logs live outside Git in `~/.kleiber/`, enforced by `scripts/check-leaks.sh`.
- **D3 — Source of Truth**: Local SQLite (`~/.kleiber/kleiber.db`) + append-only `.jsonl` session logs (`~/.kleiber/logs/`) + live Markdown export (`MEMORY.md`, `kanban.md`).
- **D4 — Provider-Agnostic Architecture**: Extensible provider registry behind a narrow ACP-ready runner port so any subscription, CLI, API, or local model (Claude Code, Antigravity `agy`, Codex/ChatGPT, OpenRouter, OpenCode, ACP) can plug in without modifying domain logic. Reference adapters implemented first: **Claude Code** and **Antigravity (`agy`)**.
- **D5 — Dual Mode**: Interactive Conductor (`xterm.js` + `tmux`) and bounded autonomous Orchestrator (`stream-json` + `.gate` verification).

## Pointers

- Engineering contract: [`AGENTS.md`](./AGENTS.md)
- Public overview & quickstart: [`README.md`](./README.md)
- Sample local config: [`config.example.json`](./config.example.json)
- Verification gate: [`.gate`](./.gate) and [`scripts/gate.sh`](./scripts/gate.sh)
