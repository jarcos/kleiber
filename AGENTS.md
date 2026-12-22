# AGENTS.md — Canonical Engineering Contract for Kleiber

This file is the canonical source of architecture and engineering rules for any human contributor or AI coding agent working on **Kleiber**.

## Language & Open-Source Policy

- **English everywhere in the repo**: documentation, README, comments, commit messages, and new code/UI identifiers must be in English. The Spanish user manual and Spanish edition of the interactive reader are maintained alongside the English editions.
- **Public repository (MIT License)**: never introduce absolute personal home paths, private emails, secrets, tokens, or references to private user projects in code, tests, or documentation. All machine-specific user configuration and data live outside Git in `~/.kleiber/`.

## The Engineering Contract

Four rules verified automatically by `.gate`:

### 1. TDD — Test First
- No production code without a test asking for it first (red → green → refactor).
- Tests specify behavior, not internal implementation details.
- Every bug fix starts with a regression test reproducing the failure.
- Never commit on red.

### 2. DDD & Hexagonal Architecture — Domain First and Isolated
- Dependencies always point inward (Interface/Presentation → Application → Domain).
- **Verified purity**: the domain layer must never import frameworks (`tauri`, `react`, `@tauri-apps/*`), persistence (`rusqlite`), async runtimes (`tokio`), or I/O (`std::fs`, `std::process`, `std::net`, `std::env`).
- Invariants and domain behavior belong in entities, value objects, and domain services — never anemic models.
- **Anti-corruption layer**: all external CLIs (`claude`, `agy`, future `ACP`, `git`, `tmux`, `rtk`) live behind narrow ports in the application layer.

### 3. SOLID — All Five Principles
- **S**: Single Responsibility.
- **O**: Open/Closed (add new agent providers or importers as adapters without editing domain logic).
- **L**: Liskov Substitution across port implementations.
- **I**: Interface Segregation (small, focused traits/interfaces).
- **D**: Dependency Inversion (wired only at the composition root).

### 4. Coverage — A Ratchet, Not an Aspiration
- Coverage floors are declared in executable config (`vitest.config.ts` and `scripts/gate.sh` via `cargo llvm-cov`).
- Floors **only go up**. Lowering a floor requires an explicit, justified decision.
- New code in domain and application layers should cover all critical branches and error paths at 100%.

## User Manual Maintenance

- Every change to user-facing functionality, including bug fixes, controls, workflows, configuration, defaults and execution behavior, must update the affected chapters and examples in [the English manual](docs/user-manual.md) and [the Spanish manual](docs/user-manual.es.md) as part of the same change.
- Review the manuals against the actual implementation, remove obsolete guidance and keep the versions current. Regenerate [the interactive bilingual reader](docs/user-manual.html) with `python3 scripts/build-manual.py` (requires Python 3 and Pandoc). Update its navigation and checklist as needed when changing the chapter structure.
- Verify that both languages describe the same behavior and run `sh .gate`. The manual tests check the source digests, app version, chapter structure and examples. A functional change is incomplete until its documentation is current, without requiring a separate documentation task or reminder.

## Verification Gate

The only definition of "done" is `sh .gate` exiting with code `0`:
1. DDD purity check (`scripts/check-purity.sh`).
2. Open-source anti-leak guard (`scripts/check-leaks.sh`).
3. Rust formatting (`rustfmt --check`), linter (`clippy -D warnings`), tests, and coverage (`cargo llvm-cov`).
4. TypeScript typecheck (`tsc --noEmit`), tests + coverage (`vitest --coverage`), and production build (`vite build`).
