<div align="center">
  <img src="./assets/kleiber-icon.svg" alt="Kleiber logo" width="112" height="112" />
  <h1>Kleiber</h1>
  <p>
    <strong>Local-first, provider-agnostic multi-agent project manager &amp; orchestrator built with Tauri v2.</strong><br />
    Conduct <strong>any AI coding agent or subscription</strong> — Claude Code, Antigravity, Codex / ChatGPT, OpenRouter, OpenCode, ACP, or local models — across all your projects from one Kanban, with fresh-context Markdown memory, smart model routing, and zero-bloat MCP injection.
  </p>

  <p>
    <a href="https://github.com/jarcos/kleiber/actions/workflows/ci.yml">
      <img src="https://github.com/jarcos/kleiber/actions/workflows/ci.yml/badge.svg" alt="CI" />
    </a>
    <a href="./LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-amber.svg" alt="MIT License" />
    </a>
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-1.80+-DEA584?logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" alt="React 19" />
  </p>
</div>

---

Named in honor of conductor **[Carlos Kleiber](https://en.wikipedia.org/wiki/Carlos_Kleiber)** — because orchestrating AI coding agents is about precision, timing, and knowing *which* instrument should play *when*, not throwing every model at maximum volume on every task.

## Why Kleiber?

Power users running AI coding agents across multiple projects quickly hit five walls:

1. **Fragmented boards** — `FEATURES.json` in one repo, `TABLERO.md` in another, stale `kanban.html` files everywhere, plus non-code projects (research, courses, ops) with no tracker at all.
2. **Long-session token burn** — 1,500+ step chat threads re-send stale history on every turn, degrading reasoning and burning subscription quotas.
3. **Overspending flagship models** — running top-tier reasoning models on boilerplate, copy edits, or mechanical tests when fast models finish them in seconds.
4. **MCP context bloat** — connecting 4–5 global MCP servers can inject **30k–70k tokens** of tool schemas *before your first prompt*.
5. **Subscription & tool silos** — progress made in one coding agent or subscription (Claude, Antigravity, Codex/ChatGPT, OpenRouter, etc.) is invisible to the others, and hitting a rate limit forces manual switching.

**Kleiber** solves all five locally on your machine — no cloud backend, no telemetry, no lock-in.

---

## Core Capabilities

| Pillar | How Kleiber Handles It |
|---|---|
| **Unified Kanban + Focus Policy** | Single local SQLite source of truth (`~/.kleiber/kleiber.db`) for both **Git repositories** and **non-code workspaces**, enforcing a configurable focus cap (2–3 prioritized projects) while keeping the full portfolio indexed. |
| **Fresh-Context Markdown Memory** | Every task starts from **0 conversation history**, fed by a deterministic Context Pack assembled from Git-auditable Markdown (`AGENTS.md`, L0 `MEMORY.md` ≤ 80 lines, decisions, and task spec) shared equally by every connected agent. |
| **Provider-Agnostic Smart Router** | Plug in **any subscription, CLI, API, or ACP agent** (Claude Code, Antigravity `agy`, Codex / ChatGPT, OpenRouter, OpenCode, or local models). Kleiber maps task complexity (`Light` / `Standard` / `Deep`) to each provider's model tiers and balances quotas with automatic failover. *Reference adapters shipping first: Claude Code &amp; Antigravity.* |
| **Zero-Bloat MCP & CLI Compression** | Starts coding tasks with **0 MCP servers by default**, injecting only project-scoped or task-required servers from `~/.kleiber/config.json` ([MCP Catalog Schema](./docs/mcp-catalog.md)) via `--strict-mcp-config` (with path-only `env_file` loading), and integrates optionally with [`rtk`](https://github.com/rtk-ai/rtk) (*Rust Token Killer*) to cut noisy shell output by 60–90%. |
| **Conductor & Orchestrator Modes** | **Conductor mode**: persistent real `tmux` sessions inspectable and controllable directly inside Kleiber (survives app restarts). **Orchestrator mode**: bounded autonomous execution over `stream-json` with deterministic `.gate` verification, retry caps, and explicit human-decision blockers (`Awaiting Decision`). |
| **Live Quotas & Failover Handoff** | Tracks remaining quota percentages, launches, and rate-limit hits in SQLite across all connected providers; on rate limit, writes a Markdown handoff under `~/.kleiber/handoffs/<project-id>/` (local state, never in the repository) that the next session for the task receives in its brief, and resumes cleanly on the highest-quota alternate provider. |
| **Telemetry, Self-Improvement & `ntfy`** | Aggregates first-try `.gate` pass rates and MCP token savings per provider/model/tier, proposes auditable routing or `MEMORY.md` rules approved in 1 click, and sends optional mobile alerts via `ntfy`. |
| **Importers, Export & `SKILL.md` Sync** | Migrate existing `FEATURES.json` or Markdown Kanban boards idempotently with zero duplicates, edit L0 `MEMORY.md`, export `kanban.md`, and sync Kleiber's 4 canonical portable `SKILL.md` files into `.claude/skills/` and `.agent/skills/` in 1 click. |

---

## Architecture

Kleiber is built strictly with **Domain-Driven Design (DDD)**, **Hexagonal Architecture (Ports & Adapters)**, **SOLID**, and **TDD** in both Rust and TypeScript:

```mermaid
flowchart TB
    subgraph Interface["Interface / Presentation"]
        UI["Tauri Webview (React 19 + TS + Tailwind)<br/>Cockpit · Kanban · Sessions · Orchestrator &amp; Insights · Portfolio · ⌘K"]
        Tray["macOS Menu Bar Tray<br/>Show / Focus / Quit"]
    end

    subgraph Application["Application (Use Cases & Narrow Ports)"]
        UC["Portfolio · Kanban · Context Pack · Smart Router · Session Runner<br/>Quota Failover · Gate Verification · Autonomous Batch · Self-Improvement · SKILL.md Sync"]
    end

    subgraph Domain["Domain (Pure Rust — 0 framework/IO imports)"]
        D["Project & Focus Policy · Task & Dependency Graph · Model Routing<br/>Zero-Bloat MCP · Quota Balancer · Gate Policy · Telemetry &amp; Proposals · Portable Skills"]
    end

    subgraph Infrastructure["Infrastructure (Adapters / Anti-Corruption Layer)"]
        SQLite["SQLite (~/.kleiber/kleiber.db) + Append-Only .jsonl Logs"]
        Agents["Provider Registry &amp; Adapters<br/>Claude CLI · Antigravity (agy) · Codex/ChatGPT · OpenRouter · ACP · tmux + rtk"]
        Ops["ShellGateRunner (.gate) · One-Shot Importers · MEMORY.md &amp; SKILL.md Sync · NtfyNotifier"]
    end

    UI --> Application
    Tray --> Application
    Application --> Domain
    Application -.->|Traits / Ports| Infrastructure
    Infrastructure -.->|Implements| Domain
```

## Inside the App

Kleiber uses a calm, keyboard-first **3-pane macOS Conductor layout** (zero form clutter, progressive disclosure):

- **Left Sidebar (`Focus`, `Attention`, `Live Quotas`)** — Pins your 2–3 prioritized projects with live status dots & open task counters, collapses parked workspaces underneath, surfaces cross-project **Decisions**, **Ready Queue**, and **Orchestrator & Insights**, and shows live subscription quota bars with 1-click reset.
- **Middle Pane (`Task Queue`)** — Switches cleanly between **`Now`** and **`Done`** tasks (hiding completed noise by default), toggles **`Conductor | Orchestrator`** execution rhythm, and provides progressive-disclosure **`+`** (New Task) and **`Workspace`** (`MEMORY.md` L0 editor, phase switcher, `Sync SKILL.md`, `Export kanban.md`, one-shot importers) drawers.
- **Right Pane (`Conductor Stage`)** — Displays the selected task's **Fresh Context Pack** strip (`0 chat history`, `AGENTS.md`, `MEMORY.md`, `0 MCP` savings, `rtk`), an inline **Decision Required** card (`Unblock & Ready`), live `tmux` / `.jsonl` / `.gate` terminal output, 1-click **`Run .gate`** & **`Failover`**, and a bottom **Conductor Composer** (`Guide Conductor`) with provider & MCP override controls.
- **Orchestrator & Insights** — Full-stage view for running bounded autonomous batches (1–5 eligible tasks, retry cap, human escalation, `ntfy`), per-model telemetry, and a 1-click **Self-Improvement Proposals** inbox.
- **`⌘K` Command Palette & macOS Menu Bar Tray** — Press `⌘K` / `Ctrl+K` anywhere to jump across workspaces, tasks, or sessions; toggle Kleiber directly from the macOS menu bar.
- **Appearance (Settings)** — Pick any installed font, size, theme mode, and accent for the interface, plus an independent font, size, line height, and color preset for the terminal. Changes apply live to running sessions and persist in `~/.kleiber/config.json`.
- **Collapsible, resizable layout** — Collapse the projects sidebar and the agents column into compact rails (project initials, agent avatars with status dots), drag the dividers to resize within limits (double-click restores the default; arrow keys work when focused), or use the `⌘K` palette. Collapsed state and widths persist under `layout` in `~/.kleiber/config.json`.
- **Terminal permission mode (Settings → General)** — Choose what every new Claude Code and `agy` terminal starts with: **Ask** (default, no extra flags), **Auto** (`claude --permission-mode auto`, `agy --mode auto`), or **Skip** (`--dangerously-skip-permissions`: agents run commands and change files without confirmation). Sign-in terminals and autonomous runs are unaffected.

### Privacy & Open-Source Hygiene by Design

- **Zero personal data in Git**: All user paths, exclusions, CLI profiles, SQLite databases, and session logs live outside the repository in `~/.kleiber/`.
- **Automated Anti-Leak Guard**: `scripts/check-leaks.sh` runs on every local gate and CI build to block accidental absolute home paths or API keys/tokens.
- **Automated DDD Purity Check**: `scripts/check-purity.sh` enforces zero framework, persistence, async runtime, or I/O imports inside `domain` layers.

---

## Install (macOS, Apple Silicon)

Download the latest `Kleiber_*_aarch64.dmg` from [GitHub Releases](https://github.com/jarcos/kleiber/releases), open it, and drag **Kleiber** into Applications. Releases are signed and notarized. `tmux` and your agent CLIs are installed separately.

Maintainers: see [Releasing Kleiber](./docs/releasing.md) for the required GitHub Secrets and how to trigger a release.

---

## Quick Start

### Prerequisites

- **Node.js** `>= 22` and **pnpm** (`corepack enable`)
- **Rust** stable toolchain (`rustup`, `cargo`, `clippy`, `rustfmt`, `llvm-tools-preview`)
- **macOS** with Xcode Command Line Tools (`xcode-select --install`)
- **tmux** (for persistent interactive sessions)
- At least one agent CLI or provider configured (`claude`, `agy`, `codex`, OpenRouter, ACP-compatible agent, etc.)

### Run Locally

```bash
# 1. Clone the repository
git clone https://github.com/jarcos/kleiber.git
cd kleiber

# 2. Install frontend dependencies
pnpm install

# 3. (Optional) Create your local configuration outside Git
mkdir -p ~/.kleiber
cp config.example.json ~/.kleiber/config.json

# 4. Run the full quality gate (DDD purity, anti-leak guard, Rust & TS tests + coverage, build)
sh .gate

# 5. Launch Kleiber in development mode
pnpm tauri dev
```

---

## Quality Gate (`.gate`)

Nothing ships on red. Running `sh .gate` executes the entire verification pipeline:

1. **DDD Purity Check** — verifies zero external/framework imports inside Rust and TypeScript domain layers.
2. **Open-Source Anti-Leak Guard** — blocks personal absolute paths and known secret/token patterns.
3. **Rust Formatting & Linting** — `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`.
4. **Rust Tests & Coverage Ratchet** — `cargo llvm-cov` (`>= 90%` lines, `>= 85%` regions).
5. **TypeScript Types, Tests & Coverage Ratchet** — `tsc --noEmit` + `vitest run --coverage` (`>= 90%` lines/statements/functions, `>= 85%` branches).
6. **Production Frontend Build** — `vite build`.

---

## Roadmap

- [x] **Phase 0 — Foundations & Open-Source Gate**: Tauri v2 + Rust + React 19 + Tailwind CSS scaffold, Hexagonal/DDD structure, CI on macOS & Linux, DDD purity check, anti-leak guard, and coverage ratchets.
- [x] **Phase 1 — Portfolio, Unified Kanban & Shared Markdown Memory**: SQLite persistence (`~/.kleiber/kleiber.db`), Git + non-code project tracking, focus-cap policy, 6-column filterable Kanban with dependency & human-blocker invariants, idempotent one-shot importers (`FEATURES.json` & Markdown), L0 `MEMORY.md` editor, and `kanban.md` exporter.
- [x] **Phase 2 — Provider-Agnostic Session Engine & Smart Launcher**: Extensible provider registry &amp; ACP-ready `AgentRunner` port (shipping **Claude Code** + **Antigravity `agy`** as reference adapters, ready for **Codex/ChatGPT**, **OpenRouter**, **OpenCode**, and custom ACP/local adapters), Conductor mode (`tmux`), Orchestrator mode (`stream-json` + append-only `.jsonl` logs), deterministic Context Pack builder, Zero-Bloat MCP selector, and optional `rtk` integration.
- [x] **Phase 3 — Multi-Subscription Quota Balancing, Failover & macOS Tray**: Configurable quota/budget tracking across any connected providers, automatic rate-limit detection with Markdown handoff failover (`~/.kleiber/handoffs/`), post-session `.gate` verification + automatic `MEMORY.md` updates, macOS Menu Bar tray, and `⌘K` command palette.
- [x] **Phase 4 — Background Orchestrator & Self-Improvement Loop**: Bounded autonomous queue (retry caps + human escalation), execution telemetry per provider/model/tier, human-approved self-improvement proposals (with 1-click `MEMORY.md` guardrail apply), `ntfy` mobile notifications, and portable `SKILL.md` sync (`.claude/skills/` &amp; `.agent/skills/`).
- [x] **Distribution** — Signed and notarized Apple Silicon `.dmg` published to GitHub Releases from version tags.
- [ ] **Next (Community & Extensions)** — Additional provider adapters (`CodexCliAdapter`, `OpenRouterAdapter`, `AcpAgentAdapter`), and embedded `xterm.js` PTY terminal widget.

---

## Contributing

Contributions are very welcome! Please read [CONTRIBUTING.md](./CONTRIBUTING.md) and [AGENTS.md](./AGENTS.md) before opening a pull request. Every change must pass `sh .gate` cleanly.

## License

Released under the [MIT License](./LICENSE).
