# CLAUDE.md

Read [`AGENTS.md`](./AGENTS.md) (canonical architecture and engineering contract), [`MEMORY.md`](./MEMORY.md) (living L0 project memory), and [`KLEIBER.md`](./KLEIBER.md) (how work flows through Kleiber: gate, commits, worktrees, autonomous runs).

Key reminders:
- **Language**: English for all repo code, docs, UI, and commit messages.
- **Open Source (MIT)**: zero personal data, absolute user paths, or secrets in Git; all local user state lives in `~/.kleiber/`.
- **Standards**: strict TDD, DDD + Hexagonal (pure domain with zero external imports), SOLID, and coverage ratchets.
- **Mandatory gate**: run `sh .gate` before committing; use `sh scripts/commit-green.sh "<message>"` to commit and push to `main`.
