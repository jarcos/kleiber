# MEMORY.md — Living Project Memory (L0)

> Short index of Kleiber's current state. Keep concise (≤ 80 lines) so any agent starts from 0 with accurate context and minimal tokens.

## Current State

- **Completed**: All 4 core MVP phases shipped on `main` (`jarcos/kleiber`): **Phase 0** (Tauri v2 + Rust + React 19 + Tailwind scaffold, MIT open-source hygiene, CI, `.gate`), **Phase 1** (SQLite portfolio & unified Kanban in `~/.kleiber/kleiber.db`, Git + non-code projects, one-shot `FEATURES.json` / Markdown importers, L0 `MEMORY.md` editor, `kanban.md` exporter), **Phase 2** (provider-agnostic `AgentRunnerRegistry` with `ClaudeCliAdapter` + `AgyCliAdapter` reference adapters, fresh-context `ContextPackBuilder`, `ZeroBloatMcpSelector`, `rtk` integration, append-only `.jsonl` logs, Conductor `tmux` / Orchestrator `stream-json` modes, Smart Launcher, Sessions inspector), **Phase 3** (live multi-provider quota balancing, automatic failover with `docs/handoffs/` Markdown handoffs, `.gate` verification + `MEMORY.md` updates, macOS Menu Bar tray, `⌘K` Command Palette), and **Phase 4** (bounded autonomous batch orchestrator with retry caps & human escalation, per-model execution telemetry, 1-click self-improvement proposals, `ntfy` mobile notifications, and portable `SKILL.md` sync across `.claude/skills/` and `.agent/skills/`).
- **Distribution (2026-12-08)**: tag `vX.Y.Z` → `release.yml` gates (with 20s macOS CI UI test timeout), signs under hardened runtime, notarizes, staples, verifies Gatekeeper (`spctl --assess`), and idempotently publishes the Apple Silicon `Kleiber_*_aarch64.dmg` + `SHA256SUMS` to GitHub Releases; Finder launches restore login-shell `PATH` (`infrastructure/shell_env.rs`).
- **Terminal file drop (2026-12-08)**: files/images dropped on any embedded terminal insert escaped, space-separated paths via Tauri native `onDragDropEvent` + `xterm.paste()` (bracketed paste → PTY → tmux). DOM drop events expose no local paths and no tmux plugin is needed; macOS drop coordinates are CSS pixels (do not rescale); keep `dragDropEnabled: true`.
- **Appearance settings (2026-12-08)**: Settings (left-hand tabs: General, Appearance, Providers, Updates) → Appearance customizes UI and terminal fonts, sizes, theme, accent, and presets; saved instantly via `cmd_save_appearance` (`appearance` key in `config.json`, theme stays in `theme`; the Settings form never overwrites either). Fonts come from CoreText. Use `text-ui-*` classes (not `text-[Npx]`) so UI text scales. Not yet checked by eye in the packaged app.
- **Concurrent Conductor sessions (2026-12-08)**: `SessionConcurrencyPolicy` (`domain/session.rs`) allows multiple concurrent Conductor (`tmux`) sessions on different tasks within the same project (sharing the working tree with a non-blocking pre-launch notice), enforces at most 1 Running session per task, and keeps Orchestrator sessions exclusive per project in both directions; Conductor stage renders live session tabs (`role="tablist"`) with task/provider/model labels and needs-input/exit indicators for background tabs (`DetachedSessionTracker` polls detached tmux panes without killing tmux on view detach); `.gate`, `MEMORY.md`, failover, and liveness reconciliation act strictly on the targeted session/task.
- **Workspace onboarding flow (2026-12-09)**: End-to-end project/workspace creation (`domain/onboarding.rs`, `application/onboarding.rs`, `FsGitWorkspaceProvisioner`, `OsDirectoryPicker`, `cmd_onboard_workspace`, `NewWorkspaceModal`) supports cloning remote Git URLs (HTTPS/SSH), connecting existing local folders, or creating new local repos/non-code workspaces; validates URL/path/focus cap before side effects, analyzes repository stack/manifests/README, persists to SQLite, optionally bootstraps `MEMORY.md`, and streams `onboarding-progress` events to the UI wizard (accessible via sidebar `+` and `⌘K`).
- **Next**: Additional community provider adapters (`CodexCliAdapter`, `OpenRouterAdapter`, `AcpAgentAdapter`), embedded `xterm.js` PTY widget, and real-world daily dogfooding with local workspaces.
- **Main branch**: `main` (direct commits gated by `.gate` + CI).

## Active Decisions

- **D1 — Naming & Language**: Named **Kleiber** (`Kleiber.app`) after Carlos Kleiber. All repository documentation, commits, and future code/UI are in **English** for open-source accessibility.
- **D2 — Open Source First (MIT)**: Public repo `jarcos/kleiber`; all personal paths, exclusions, databases, and logs live outside Git in `~/.kleiber/`, enforced by `scripts/check-leaks.sh`.
- **D3 — Source of Truth**: Local SQLite (`~/.kleiber/kleiber.db`) + append-only `.jsonl` session logs (`~/.kleiber/logs/`) + live Markdown export (`MEMORY.md`, `kanban.md`).
- **D4 — Provider-Agnostic Architecture**: Extensible provider registry behind a narrow ACP-ready runner port so any subscription, CLI, API, or local model (Claude Code, Antigravity `agy`, Codex/ChatGPT, OpenRouter, OpenCode, ACP) can plug in without modifying domain logic. Reference adapters implemented first: **Claude Code** and **Antigravity (`agy`)**.
- **D5 — Dual Mode**: Interactive Conductor (`xterm.js` + `tmux`) and bounded autonomous Orchestrator (`stream-json` + `.gate` verification).
- **D6 — Releases**: Apple Silicon only, published directly (no draft), bundle identifier `dev.kleiber.desktop`; credentials live only in GitHub Secrets.

## Pointers

- Engineering contract: [`AGENTS.md`](./AGENTS.md)
- Public overview & quickstart: [`README.md`](./README.md)
- Release process: [`docs/releasing.md`](./docs/releasing.md)
- Sample local config: [`config.example.json`](./config.example.json)
- Verification gate: [`.gate`](./.gate) and [`scripts/gate.sh`](./scripts/gate.sh)
