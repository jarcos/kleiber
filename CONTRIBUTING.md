# Contributing to Kleiber

Thank you for your interest in contributing to **Kleiber**. This repository enforces strict engineering standards verified automatically by `.puerta` and GitHub Actions CI.

## Language

All public documentation, code, tests, UI copy, comments, and commit messages are written in **English**.

## Mandatory Rules

1. **TDD (Test First)**: No production code without a failing test first (red → green → refactor).
2. **DDD & Hexagonal Architecture**:
   - Dependencies always point inward: `interfaces`/`presentation` → `application` → `domain`.
   - Domain layers (in both Rust and TypeScript) must have **zero** imports of frameworks, I/O, databases, async runtimes, or external processes.
3. **SOLID & Narrow Ports**: Every external integration (agent CLIs, SQLite, Git, filesystem, notifications) lives behind a narrow port trait/interface.
4. **Coverage Ratchet**: Declared coverage thresholds in `vitest.config.ts` and `herramientas/puerta.sh` only go up. New code in domain and application layers should target 100% coverage.
5. **Open-Source Hygiene (Zero Leaks)**: Never include personal absolute paths, private emails, private project names, or secrets in code, fixtures, or docs. All user-specific state belongs in `~/.kleiber/`.

## Verification Before Committing

Always run the full verification gate:

```bash
sh .puerta
```

Only changes that pass `.puerta` with exit code `0` are accepted.
