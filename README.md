<div align="center">
  <img src="./assets/kleiber-icon.svg" alt="Kleiber logo" width="112" height="112" />
  <h1>Kleiber</h1>
  <p>
    <strong>Local-first, provider-agnostic multi-agent project manager &amp; orchestrator built with Tauri v2.</strong><br />
    Manage Git and non-code projects, run Claude Code, Antigravity or Codex, and review results from one desktop workspace.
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

**[Interactive user manual in Spanish and English](./docs/user-manual.html)** · [English Markdown edition](./docs/user-manual.md) · [Spanish Markdown edition](./docs/user-manual.es.md)

Open `docs/user-manual.html` locally in a browser to search all chapters, switch languages, track setup steps or print the manual. The reader works offline. Keep the checkout alongside it for links to project files. Use the [FEATURES.json importer](./docs/user-manual.md#import-and-export) to load the [review findings](./docs/review-bugs.json).

Every user-facing change updates both Markdown editions. Regenerate the reader with `python3 scripts/build-manual.py` (Python 3 and Pandoc) and run `sh .gate` to check synchronization. See [AGENTS.md](./AGENTS.md#user-manual-maintenance).

## Why Kleiber?

Power users running AI coding agents across multiple projects quickly hit five walls:

1. **Fragmented boards** — `FEATURES.json` in one repo, `TABLERO.md` in another, stale `kanban.html` files everywhere, plus non-code projects (research, courses, ops) with no tracker at all.
2. **Long-session token burn** — 1,500+ step chat threads re-send stale history on every turn, degrading reasoning and burning subscription quotas.
3. **Overspending flagship models** — running top-tier reasoning models on boilerplate, copy edits, or mechanical tests when fast models finish them in seconds.
4. **MCP context bloat** — connecting 4–5 global MCP servers can inject **30k–70k tokens** of tool schemas *before your first prompt*.
5. **Subscription & tool silos** — progress made in one coding agent or subscription (Claude, Antigravity, Codex/ChatGPT, OpenRouter, etc.) is invisible to the others, and hitting a rate limit forces manual switching.

Kleiber stores portfolio data and execution metrics locally. Agent CLIs, remote Git operations, optional alerts and update checks can contact external services.

---

## Core Capabilities

| Feature | What you can do |
|---|---|
| [Workspaces](./docs/user-manual.md#workspaces) | Clone, connect or create projects, set focus limits and maintain project conventions. |
| [Tasks](./docs/user-manual.md#tasks) | Scope work with an agent or create it manually, attach images, order tasks, resolve decisions and import or export boards. |
| [Shared context](./docs/user-manual.md#launch-and-context) | Share Markdown memory, sync portable skills, select [MCP tools](./docs/mcp-catalog.md) and request optional `rtk` compression. |
| [Smart routing](./docs/user-manual.md#providers-and-quotas) | Choose a model by complexity and remaining capacity, override the provider, resume a CLI conversation or request a handoff. |
| [Execution and verification](./docs/user-manual.md#verification) | Work interactively in tmux, run a single autonomous task or a bounded batch, or schedule portfolio work with God Mode. Verification rules vary by mode. |
| [Insights and alerts](./docs/user-manual.md#insights-and-alerts) | Review local per-model metrics, approve memory rules and receive optional ntfy notifications. |

---

## Architecture

Kleiber is built strictly with **Domain-Driven Design (DDD)**, **Hexagonal Architecture (Ports & Adapters)**, **SOLID**, and **TDD** in both Rust and TypeScript:

```mermaid
flowchart TB
    subgraph Interface["Interface / Presentation"]
        UI["Tauri Webview (React 19 + TS + Tailwind)<br/>Task Queue · Conductor · Orchestrator &amp; Insights · God Mode · ⌘K"]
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
        Agents["Provider Registry &amp; Adapters<br/>Claude CLI · Antigravity (agy) · Codex CLI · tmux"]
        Ops["ShellGateRunner (.gate) · One-Shot Importers · MEMORY.md &amp; SKILL.md Sync · NtfyNotifier"]
    end

    UI --> Application
    Tray --> Application
    Application --> Domain
    Application -.->|Traits / Ports| Infrastructure
    Infrastructure -.->|Implements| Domain
```

## Inside the App

Use the **projects sidebar** for Focus, parked workspaces, Decisions, Ready Queue, Live Quotas and Settings. The middle pane groups tasks under **Now** and **Done**. The **stage** shows context, live terminal tabs or recent session output. **Orchestrator & Insights** and **God Mode** each open a dedicated view.

Press **⌘K** to navigate, **⌘,** for settings or **⌘/** for [shortcuts](./docs/user-manual.md#keyboard-reference). Customize [appearance and layout](./docs/user-manual.md#personalization-and-updates) and review [terminal permissions](./docs/user-manual.md#permissions) before launching.

### Privacy & Open-Source Hygiene by Design

- **Zero personal data in Git**: Kleiber keeps local configuration, SQLite data and logs under `~/.kleiber/` by default. Review generated workspace files before committing.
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
- An installed and authenticated `claude`, `agy` or `codex` CLI for agent tasks

### Run Locally

```bash
# 1. Clone the repository
git clone https://github.com/jarcos/kleiber.git
cd kleiber

# 2. Install frontend dependencies
pnpm install

# 3. (Optional) Create your local configuration outside Git
mkdir -p ~/.kleiber
cp -n config.example.json ~/.kleiber/config.json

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
- [x] **Phase 1 — Portfolio and shared memory**. SQLite task tracking, focus policy, six task statuses, one-shot importers, Markdown memory and board export.
- [x] **Phase 2 — Session engine**. Agent adapters, smart routing, context packs, MCP selection, embedded xterm.js terminals and autonomous execution.
- [x] **Phase 3 — Quotas and verification**. Local estimates, live agy usage, manual failover with Markdown handoff, gate verification, menu bar and command palette.
- [x] **Phase 4 — Automation and improvement**. Bounded batches, telemetry, proposals, notifications and portable skills. God Mode adds continuous scheduling and automatic provider switching on rate limits.
- [x] **Distribution** — Signed and notarized Apple Silicon `.dmg` published to GitHub Releases from version tags.
- [ ] **Next (Community & Extensions)** — Additional provider adapters for OpenRouter and ACP.

---

## Contributing

Contributions are very welcome! Please read [CONTRIBUTING.md](./CONTRIBUTING.md) and [AGENTS.md](./AGENTS.md) before opening a pull request. Every change must pass `sh .gate` cleanly.

## License

Released under the [MIT License](./LICENSE).
