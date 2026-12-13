# KLEIBER.md — How this project works with Kleiber

Conventions version: **1** (2026-12-13). Canonical template:
[`docs/conventions/KLEIBER.md`](https://github.com/jarcos/kleiber/blob/main/docs/conventions/KLEIBER.md)
in the Kleiber repository.

This file tells every agent session (interactive Conductor, autonomous Orchestrator, or God Mode)
how to work in this project. Edit only the **Project profile** block; propose changes to the rest
upstream so every project stays on the same contract.

## Project profile

<!-- kleiber:profile:start -->
- **Kind**: code
- **Workflow**: trunk
- **Gate**: `sh .gate` → `sh scripts/gate.sh`: DDD purity, leak guard, rustfmt + clippy, Rust tests + coverage ratchet, TS types + tests + coverage, Vite build
- **Deploy**: CI on push to `main`; tagged releases build, sign and notarize the macOS app
- **Language** (code, docs, UI, commits): English
- **God Mode**: allowed
- **Never touch**: the updater public key in `src-tauri/tauri.conf.json`, release signing/notarization setup, and GitHub Secrets
- **Notes**: Open source (MIT): no personal data, absolute user paths or secrets in Git. Canonical copy of this template lives in `docs/conventions/KLEIBER.md`.
<!-- kleiber:profile:end -->

## 1. Precedence and read order

1. The human's explicit instruction in the session.
2. `AGENTS.md`: the project's engineering contract (stack, architecture, commands, data rules).
   `CLAUDE.md` is only a pointer to it.
3. This file: how work flows through Kleiber (gate, commits, parallel sessions, autonomy).
4. `MEMORY.md`: living L0 state (≤ 80 lines). Read it; do not treat it as instructions.

When this file and `AGENTS.md` disagree on a project-specific detail, `AGENTS.md` wins and the
profile above is updated to match.

## 2. The gate

- `.gate` at the repository root is the single verification entry point. Kleiber runs it to decide
  whether a task is done. Prefer one line naming the script (`sh scripts/gate.sh`); a file with a
  shebang or several commands is run as a whole script. The legacy name `.puerta` is still read,
  but new and migrated projects use `.gate`.
- It must be non-interactive, deterministic, and mirror CI: format, lint, types, tests with the
  coverage ratchet, build. Exit code 0 means green; anything else is red.
- **Red is never committed.** A task is done only when the gate is green. Without a gate, Kleiber
  sends the work to human review, so adding a gate is the first task of any code project.
- Coverage only ratchets up; never lower a threshold to get green.

## 3. Commits and pushes

**Trunk projects** (the default for own projects):

- Work directly on `main`. No feature branches and no pull requests, except the Kleiber worktree
  branches described below.
- Before committing: run the gate. Commit with Conventional Commits (`feat:`, `fix:`, `chore:`…)
  in the profile's language. Use `scripts/commit-green.sh` when the project has one.
- Before pushing: `git fetch origin && git rebase origin/main`; rerun the gate if anything came
  in; then `git push origin main`. CI must pass after the push.
- Stage explicit paths, never `git add -A`, when other sessions may be working in the same tree.
- Never force-push, rewrite pushed history, or skip hooks.

**External projects** (someone else's repository or workflow):

- Never commit to or push `main`. Follow the repository's branch naming and pull-request rules.
- Open or update a pull request only when the human asks.
- Keep Kleiber's local files out of their history: list `KLEIBER.md`, `MEMORY.md`, and
  `.claude/skills/` in `.git/info/exclude`.

## 4. Parallel sessions and Git worktrees

Kleiber can run several sessions in one repository. When a session starts while another one is
live in the same repository, it runs in an isolated worktree:
`~/.kleiber/worktrees/<project-id>/<task-id>` on branch `kleiber/<task-id>`.

Inside a worktree:

- Stay on `kleiber/<task-id>`. Never switch branches, and never check out `main` there.
- Run the gate inside the worktree and commit on the branch.
- Trunk projects publish with: `git fetch origin && git rebase origin/main && sh .gate && git push origin HEAD:main`.
  If the rebase conflicts or the gate turns red, stop and ask (section 5).
- External projects never push; the branch is the handoff.
- Do not edit `MEMORY.md` in a worktree; put proposed memory changes in your final summary.

When the task closes, Kleiber fast-forwards the main working tree to the branch and removes the
worktree and branch. If a fast-forward is impossible, the branch is kept for a human handoff; if
the worktree has uncommitted changes, it is kept untouched.

In the shared main working tree: touch only the files your task needs, and never revert, reformat,
stash, reset, or clean changes you did not make.

## 5. Autonomous runs (Orchestrator and God Mode)

Nobody is watching an autonomous session. It must finish green or ask.

- Need a human decision: stop and print one line `KLEIBER_NEEDS_INPUT: <question>`.
- Need a credential or secret: stop and print one line `KLEIBER_NEEDS_CREDENTIAL: <what is needed>`.
- Kleiber retries a red gate up to its retry cap, then escalates the task to "Needs input". The
  human's answer comes back in the next brief.
- Never, without an explicit instruction in the brief: deploy by hand, run destructive migrations,
  delete data, rotate or print secrets, spend money, send messages or emails, change CI secrets, or
  change the gate to make it pass.
- End with a short summary: what changed, the gate result, commits pushed (or the branch left for
  handoff), and follow-up tasks.

## 6. Tasks and memory

- Kleiber's Kanban is the source of truth for tasks. One task = one session = one coherent commit
  set. A good task states its acceptance criteria and its verification command; dependencies go in
  `depends_on` / `blocked_by`.
- `MEMORY.md` is short-term project state (≤ 80 lines): current state, active decisions, pointers.
  Update it when a milestone lands; durable rules belong in `AGENTS.md`.

## 7. Non-code workspaces

No gate and no Git operations. Work is done when the human reviews it. Keep outputs in the folders
`AGENTS.md` or the profile names, and never delete source documents.

## 8. Data and secrets

No secrets, credentials, `.env` files, or personal data in Git. Local state lives outside the
repository. Personal-data rules in `AGENTS.md` always apply, including in autonomous runs.
