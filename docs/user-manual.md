# Kleiber user manual

For the macOS desktop app in the **0.2.1 source tree**. Kleiber keeps projects, tasks, Project Lead threads and session records on your Mac. You can organize work without an agent. When you launch one, its CLI can send project content to its provider and change files with the permissions you give it.

[First task](#first-task) · [Workspaces](#workspaces) · [Navigation](#navigation) · [Tasks](#tasks) · [Import and export](#import-and-export) · [Memory and skills](#memory-and-skills) · [Providers and quotas](#providers-and-quotas) · [Permissions](#permissions) · [Launch and context](#launch-and-context) · [Terminal](#terminal) · [Resume and failover](#resume-and-failover) · [Parallel work](#parallel-work) · [Verification](#verification) · [Batches](#batches) · [God Mode](#god-mode) · [Insights and alerts](#insights-and-alerts) · [Personalization and updates](#personalization-and-updates) · [Troubleshooting](#troubleshooting)

## First task

1. On Apple Silicon, open the signed `Kleiber_*_aarch64.dmg` from [Releases](https://github.com/jarcos/kleiber/releases) and drag Kleiber into Applications. For a source build, see the [development quick start](../README.md#quick-start). Install Git for repository work, your chosen agent CLI for AI work and `tmux` for interactive sessions.
2. Open **Settings & Subscriptions** with **⌘,**. In **Providers**, leave only installed, usable providers connected. Save, reopen and check sign-in. Keep **General → Default terminal permission mode** on **Ask** while learning the CLI's own defaults.
3. Click **+** beside **Focus**. Choose **Local Folder**, browse to a trusted practice repository with a working `.gate`, choose **Prioritized**, review the workflow, connect and select **Open Workspace**. Onboarding can write files, as described below.
4. Ask the **Project Lead** directly in the center chat (for example, “Fix the setup example in README.md and run the existing gate”) to create and launch an isolated subagent terminal immediately. Or open the right inspector's **Tasks** tab, click **+ Task**, choose **Manual**, enter “Fix the setup example” with **Medium** and **Light**, and click **Create task**.
5. Click any subagent card or open the right inspector's **Terminal** tab to watch and chat inside its live tmux terminal, or post updates back with **Sync to Lead**. Review the diff before closing, then click **Run .gate**. A pass closes the session, records the result in the Lead thread and moves the task to **Done**. A failure leaves it open for corrections.

For a first run without a CLI, create a **New Local → Non-Code Workspace**, add “Proofread course outline” manually via **+ Task** and try **Workspace tools → Export kanban.md**. After checking the outline yourself, use **Mark Done**.

## Workspaces

Open **New Project / Workspace** from Focus or **⌘K**. Choose the source before editing the suggested name and local path.

| Source | What to provide | Example |
|---|---|---|
| Clone Git Repo | A remote URL and a new or empty destination. Git handles authentication. | Use `https://github.com/jarcos/kleiber.git` or SSH form `git@github.com:jarcos/kleiber.git`. Check the inferred name and path. |
| Local Folder | An existing folder. Use **Auto-detect (.git)** or specify Git Repository or Non-Code Workspace. | Connect `~/Projects/atlas` without cloning it again. |
| New Local | A new or empty folder. Choose Git Repository to run `git init`, or Non-Code Workspace for plain files. | Create `~/Projects/field-notes` for research. |

**General → Default Workspaces Folder** sets the suggested base for new work. Leave it empty to infer a base from registered projects or fall back to `~/Projects`. Avoid parent traversal segments in the path. For a nonempty destination choose **Local Folder**.

**Initial Phase** defaults to **Queue**. Only **Prioritized** projects occupy Focus slots. **Active**, **Pilot**, **Clock** and **Queue** remain accessible under **parked workspaces**. Change phase in **Workspace → Focus Phase**. The default cap is three. Settings → General offers one through five. If full, move a focused project to another phase before promoting one. Parking does **not** exclude a project from automation.

### Workflow and project files

For Git, choose **Trunk** for direct work on main or **External** for task branches and pull requests. **Auto** chooses trunk without a remote or when the remote owner matches the local GitHub CLI login. Other remotes, including uncertain ownership, default to external. For a team repository, explicitly choose External if main is protected. These are instructions for agents. Repository permissions still apply.

Watch setup progress and review the analysis report for the detected stack, manifests, branch, gate and project files. The wizard can bootstrap a missing `MEMORY.md` and creates a profiled `KLEIBER.md` if absent. Existing copies are preserved. For external Git projects, Kleiber adds `KLEIBER.md`, `MEMORY.md` and `.claude/skills/` to `.git/info/exclude`. Review changes before committing, especially other generated files.

Edit the **Project profile** between its markers in [KLEIBER.md](./conventions/KLEIBER.md) to record deployment, language and files agents should leave alone. To update older conventions, open **Settings → Conventions → Preview refresh**. Inspect each result, then use **Refresh** for one project or **Refresh all** for outdated copies. This writes immediately, rechecking files and preserving profile text. Back up edits outside the markers because the template replaces that text. Missing files, invalid versions and ambiguous markers do not receive a blind replacement. Newer versions stay intact.

## Navigation

The left sidebar selects a project or a portfolio view. Inside a project, the center stage hosts a single live **Project Lead** conversation that spawns subagent terminals directly and renders live subagent status cards inline. A collapsible right **Inspector** switches between **Tasks** (Active and Done), **Terminal** (live embedded tmux session with bidirectional **Sync to Lead**), and **Memory** (`MEMORY.md` and `lead-thread.md`). The cross-project **Ready Queue** retains the classic three-pane task list and stage. The app initially prefers a prioritized project. Each project's count covers open tasks. An amber dot indicates a pending decision, blue indicates running work, green indicates other open work and a muted dot indicates no open work. Decisions take precedence.

| View | Use it to |
|---|---|
| Active | Review one project's Awaiting Decision, In Progress, Verification, To Do and Backlog tasks inside the right inspector's **Tasks** tab. |
| Done | Find completed work in the selected project. Six statuses appear as groups and export headings. There is no six-column drag board. |
| Inbox | Triage every blocked decision, failed verification gate, quota pause, Autopilot question and terminal waiting for input across all projects in one unified queue. |
| Ready Queue | Find To Do and In Progress tasks across projects in the three-pane queue. Check dependencies before launching. This list also includes tasks that cannot yet run. |
| Orchestrator & Insights | Run a finite batch, review statistics or decide on proposals. |
| Autopilot | Manage continuous God Mode scheduling, manual session supervision, questions and project exclusions. The sidebar status indicator opens this view too. |

**⌘K** searches titles, subtitles and badges. Type part of a path, task title, model or session summary, then click a result. Up to 12 results appear. **Start** results select an open task for inspection. Use the stage to launch. Session results open that exact session in the **Terminal** tab. For an earlier one, **Back to latest** returns to the current attempt.

### Keyboard reference

| Keys | Action |
|---|---|
| ⌘K · ⌘, · ⌘/ or ⌘? | Toggle the palette, Settings or keyboard reference, respectively. |
| ⌘1 through ⌘9 | Select a terminal tab by position in the active project. |
| ⌘⇧[ or ⌘⇧] | Cycle backward or forward through those tabs, wrapping at the ends. |
| ⌘T | Launch the selected idle To Do, Backlog or In Progress task using the current mode. Otherwise open New Task when available. Use **+** to create a task unconditionally. |
| ⌘W | Close a dialog or dismiss an exited tab. A running session stays alive. |
| ⌘B | Hide or show the whole sidebar for this app session. |
| Option+↑ or Option+↓ | Move a focused task within its group. |
| Esc | Dismiss dialogs or cancel a task drag. Save drafts before closing. |

Command shortcuts work even with the terminal focused. Control sequences stay available to the CLI. Click the macOS menu bar icon or **Show Kleiber** to focus the window. Its menu also toggles God Mode, stops all God Mode sessions or quits Kleiber. The app menus provide About, edit commands, hiding, window sizing and full screen.

## Tasks

### Create and refine

**Manual** saves a To Do task with a required title, optional specification, priority and complexity. Medium and Standard are the defaults. Priority orders autonomous work. Complexity selects a model tier. For a short but urgent copy fix, choose High and Light. For a design review with several constraints, try Standard or Deep. Use JSON import for explicit dependency codes and per-task checks.

**Ask Agent** opens a scoping conversation. Choose the project, leave provider selection on Auto or select an enabled CLI. Auto uses the Light tier and available quota. Each successful scoping or refinement turn records a Light launch. Try “Scope a CSV export with tests for empty results. Ask which separator we support.” Click **Scope with Agent**. A successful turn **already saves** a task. Review its status, provider, summary and follow-up questions. Answer “Use commas and preserve quoted fields” with **Refine Task** to update the same card. **Close Session** leaves it saved. **Start Implementing Now**, when shown, launches it using the current execution settings. Check the stage provider separately from the scoping provider.

Scoping uses project memory, the current conversation and any existing task being refined. A blocker can produce Awaiting Decision. A response reporting started execution can produce In Progress. If the CLI returns unstructured text, check the fallback task generated from your prompt. Revisit **Now** in the chosen project if a manual save into another workspace leaves the old view selected.

### Attach images

In either creation mode, drop files onto the image box or click **Choose images…**. For a layout task, attach `before.png` and `expected.webp` and describe the difference. Review thumbnails and remove mistakes with **×**. Each task accepts up to eight nonempty PNG, JPEG, GIF or WebP files, at most 10 MiB each. Equal sizes and matching filenames ignoring ASCII case count as duplicates.

Manual creation rolls back a failed copy. Ask Agent checks inputs before scoping, sends paths in the prompt and attaches copies after saving. If that last step fails, the task remains. Correct the files and refine it. Earlier attachments survive refinement. The stage shows stored thumbnails, names and sizes and allows removal. A provider without image access needs a written description.

### Organize, pause and remove

- Drag a task to the insertion line, or focus it and use Option+↑/↓. Only tasks in the same project and status move relative to one another. The order persists and affects export. It does not change automated scheduling.
- Use **Show full spec** for long descriptions and check **Depends on** when shown. An unfinished dependency prevents starting, verifying or completing the dependent task. Finish the prerequisite first.
- With the composer visible, select **Pause / Block**, enter “Choose the CSV delimiter” and submit. Find it in **Decisions**. **Unblock & Ready** clears the blocker and returns it to To Do without launching. Starting directly can clear a blocker, so resolve the decision first. This control records a decision request. It does not suspend a terminal process. If there is a God Mode input request, reply from the task stage with **Answer & Send** for a live terminal or **Answer & Re-queue** for an ended session. The queue distinguishes **Blocked · Decision**, **Needs input · God Mode**, **Blocked · .gate red** and **Paused · Quota**. The Decisions count includes all blocked tasks, while the God Mode count is for open input requests.
- **Delete task → Confirm delete** removes the task, associated session records and copied attachments. **Keep task** cancels. Deletion is unavailable during a running session. Separately stored logs, exports and repository changes can remain.

## Import and export

Select the destination project, open **Workspace → One-Shot Import**, choose the format, type a local file path and click **Import**. The notice reports imported and skipped counts. File names are flexible. Use trusted inputs because verification commands can run in the workspace.

### FEATURES.json

Save this example as `~/Projects/atlas/FEATURES.json` in a practice project with a gate.

```json
{
  "tasks": [
    {
      "id": "atlas-schema",
      "title": "Define the export columns",
      "why": "Readers need a stable CSV header.",
      "detail": "Document the header and add an empty-result test.",
      "priority": 1,
      "check": "sh .gate"
    },
    {
      "id": "atlas-export",
      "title": "Write the CSV exporter",
      "depends_on": ["atlas-schema"],
      "blocked_by": "Confirm the delimiter",
      "priority": 3,
      "done": false
    }
  ]
}
```

The first task starts in To Do. The second needs a decision and the first task's completion. Unblocking clears only the decision.

| Field | Import behavior |
|---|---|
| `tasks` | Required array on a JSON object. The legacy key `tareas` also works. |
| `id`, `title` | Required strings. Use unique, nonempty codes and titles. Kleiber prefixes the internal ID with the project ID and keeps the original code. |
| `why`, `detail` | Optional strings joined with a blank line to form the description. A `description` key alone is ignored. |
| `priority` | Unsigned integer from 0 to 255. 1–2 map to High, 3–4 to Medium, all others to Low. Omission gives Medium. Imported complexity is Standard. |
| `check` | Optional shell command overriding project gate detection. Omit it to use the project default. |
| `depends_on` | Array of prerequisite codes or task IDs. Keep them within the project and avoid cycles, including a task's own code. Use project-specific codes to avoid portfolio collisions. |
| `done`, `blocked_by` | Boolean true selects Done. Otherwise a nonblank blocker string selects Awaiting Decision. Remaining tasks become To Do. |

Legacy field aliases include `titulo`, `porque`, `detalle`, `prioridad`, `depende_de`, `hecha` and `bloqueada_por`. Use one spelling per field.

To load the [confirmed findings from the original 0.1.26 review](./review-bugs.json), choose **FEATURES.json** in the Kleiber project and enter the checkout path, for example `~/Projects/kleiber/docs/review-bugs.json`. These become open tasks with `sh .gate` checks. **Turn off God Mode or exclude this project before importing** if you want to review the queue first. The file contains confirmed code paths, fixture reproductions and a test environment error from that review. Check each item against current behavior before importing it, since later fixes can resolve earlier findings. Unverified native behavior is excluded.

### Markdown Kanban

Save this as `~/Projects/atlas/board.md` and select **Markdown Kanban**.

```markdown
## To Do — High
- [ ] **Check the header**: compare it with the agreed column order
## Backlog
- [ ] Consider a second output format
## Done
- [x] Collect sample rows
```

Use headings of level two or deeper and dash checkboxes. A leading bold title separates the description. Checked boxes win over the section. In Progress, Verification, Awaiting Decision, Backlog and Done headings set status. Backlog sets Low priority. A plain To Do heading resets Medium and a High heading sets High. Codes follow checklist order (`md-1`, `md-2`, …).

Both importers skip matches by internal ID, external code or case-insensitive title within the project, including duplicates in one file. Reimporting does not update existing rows. Reordering or combining Markdown lists can reuse codes. Use stable JSON IDs for ongoing additions. If validation fails partway, check which earlier rows were saved before retrying.

**Export kanban.md** writes a fresh six-section snapshot to the workspace root with counts, status checkboxes, codes, blocker text and image names. SQLite remains authoritative. Edits to the snapshot do not update tasks, and reimporting it cannot restore every field.

## Memory and skills

Open the right inspector's **Memory** tab (or click **MEMORY.md** in the project header or **Workspace tools**). Edit `MEMORY.md` and click **Save**, or edit the Project Lead's portable conversation log (`lead-thread.md`) and click **Save thread**. Every project's durable memory and Lead thread live in plain local Markdown files rather than inside a provider's cloud history, so switching or failing over providers never loses project context. The counter warns beyond 80 lines for `MEMORY.md`. The brief includes the text even when over that target. Keep durable facts near the top, for example “Exports use UTF-8. Run sh .gate. Schema decisions live in docs/export.md.”

**Auto-fill from repo writes a replacement immediately**, using repository metadata and current tasks. Save a copy of custom text before using it. This differs from the wizard's preserve-existing behavior. A missing file can appear as an initial template until saved.

**Sync SKILL.md** writes four built-in instructions into both `.claude/skills/` and `.agent/skills/`, each under its own folder. Review local edits first. Use `kleiber-triage` to break down work, `kleiber-start-task` to begin, `kleiber-handoff` to summarize progress and `kleiber-verify` to audit completion. For example, inspect `.agent/skills/kleiber-verify/SKILL.md` before a release. **Migrate handoffs** moves legacy handoff files into local state as described [below](#resume-and-failover).

## Providers and quotas

Go to **Settings → Providers**. New installations default to Claude Code and Antigravity profiles. Use **+ Connect Provider**, select a preset, give it a recognizable name and specify the executable and optional config directory. Click **Add Provider → Save Settings**. Reopen Settings and click **Re-check Status**. **Disconnect** disables a profile, **Connect** re-enables it and **Remove** drops it from the configuration. Keep at least one profile. Save these changes before checking them.

| Runnable adapter | Readiness and sign-in | Example |
|---|---|---|
| Claude Code | Checks `claude auth status`. **Sign in** runs `claude auth login`. | Add a second profile with its own `~/.claude-review` directory. The adapter passes `CLAUDE_CONFIG_DIR`. |
| Antigravity | Checks `agy usage --json`. Sign-in opens `agy`. | Use a custom executable path if Finder cannot locate the binary. The adapter does not apply the config directory field. |
| Codex CLI | Checks `codex --version`. Ready confirms binary availability only. **Sign in** runs `codex login`. | Launch, scoping and **Sign in** use the selected directory as `CODEX_HOME`. For example, set the config directory to `~/.codex-review`, save and sign in to that profile. A blank config directory uses the CLI default. |

Follow the official CLI prompts in the embedded sign-in terminal, open any login link, then click **Done & Re-check**. Keep credentials out of task descriptions. A missing CLI requires installing it or correcting its binary path. Automatic task routing, Failover and God Mode skip kinds without a runner. OpenRouter / OpenAI-compatible API, ACP and Custom CLI presets can be stored, but this build cannot execute them. Explicitly choosing an unsupported provider returns an error.

### Read and calibrate capacity

**Live Quotas** shows remaining five-hour and weekly windows and available reset times. The sidebar sync button and startup probe fetch actual usage for enabled **agy** profiles. Other adapters use local estimates or manual calibration. A failed probe can leave prior readings in place. In **Providers**, enter remaining percentages and click **Sync Quotas** on that profile to apply them. The sidebar reset control sets both local values to 100%. It cannot renew a subscription.

| Tier | Typical task | Effort | Estimated five-hour / weekly cost in percentage points |
|---|---|---|---|
| Light | Fix a typo | Low | 3 / 1 |
| Standard | Add CSV export | Medium | 10 / 3 |
| Deep | Redesign a data model | High | 20 / 6 |

The router uses the lower remaining percentage and chooses the eligible profile with the most capacity. The threshold is the **weekly** estimate for the tier. For example, 75% five-hour and 4% weekly gives 4% effective. That can cover Standard but falls below Deep's 6%. Regular provider overrides also need enough quota. Detected rate limits can zero the local five-hour window. The model comes from the profile's tier mapping. See [config.example.json](../config.example.json) for the `providers[].models` structure.

## Permissions

**Settings → General → Default terminal permission mode** affects new Conductor agent terminals, including resumed terminals. Existing terminals, sign-in, scoping and unattended commands keep their own behavior. Save Settings before launching.

| Mode | Claude Code and agy | Codex |
|---|---|---|
| Ask (default) | No extra flags. Check each CLI's defaults, especially agy's own Auto setting. | Uses the CLI configuration. |
| Auto | Requests the corresponding CLI auto mode. | Requests a workspace-write sandbox with on-request approval. |
| Skip | Skips permission prompts. | **Bypasses approvals and the sandbox.** |

For example, choose Ask before reviewing a new clone and inspect the CLI's actual permissions. Skip allows commands and file changes without confirmation. The setting also covers the terminals the Project Lead starts.

## Launch and context

Select a task and choose **Conductor** for a live conversation or **Orchestrator** for one noninteractive run. The stage shows the recommended provider, model and context estimate when a plan is available. Inspect **Command preview** before the first launch. In a project, the **Terminal** tab holds the mode selector. The task list identifies recorded Codex sessions with a CODEX badge. Choose **Auto** or override the provider in the composer. Check the selection, capability field and any unsent text again when switching tasks.

- Click **Start Agent** or **Run Autonomous** for the selected mode. To include a particular instruction, type it under **Guide Conductor** and submit with the arrow or Enter instead. For example, “Keep the existing JSON API unchanged.” Submission starts work immediately. During a live interactive run, type directly in its terminal.
- A fresh brief includes the task, priority, tier, verification guidance, an `AGENTS.md` reading instruction when present, L0 memory, selected MCP names, image paths, the latest available handoff and any operator note. **0 chat history** describes a fresh start. Resume can reuse a CLI conversation.
- **General → Enable rtk** adds guidance to use the optional Rust Token Killer CLI for verbose commands. Install it separately. The indicator reflects a preference. It does not measure compression or ensure the agent used it.
- A single **Run Autonomous** waits for the CLI and collects output. Claude and agy use stream JSON, Codex uses JSON execution in a workspace-write sandbox. On return, inspect the summary and recent log entries, then run verification yourself. Use a batch or God Mode for automatic checks. With God Mode enabled, an idle manual Conductor session in an included project can also be verified automatically.

### Select MCP tools

MCP servers supply tools to an agent. When no catalog entry matches, Kleiber selects none. Open the MCP button in the composer and enter comma-separated capabilities such as `design, browser`. Hover over the stage MCP count for selected names. Clear the field when done. The composer reflects requests, while a project may already have automatic selections.

Manage the catalog in **Settings → MCP servers**. Changes there are saved at once and apply to new sessions. You can also edit `mcpCatalog` in `~/.kleiber/config.json` while Kleiber is closed. This example entry uses a stdio server that you would replace with yours.

```json
{
  "name": "atlas-tracker",
  "projects": ["Atlas"],
  "command": "~/.local/bin/tracker-mcp",
  "args": ["--stdio"],
  "env_file": "~/.config/atlas/tracker.env",
  "estimated_schema_tokens": 4000
}
```

A nonempty project list matches a project name or ID automatically, ignoring case and surrounding spaces. A capability request cannot enable it elsewhere. For opt-in use instead, omit `projects` and supply `"capabilities": ["tracker"]`. Batch, God Mode and manual Failover start without the composer's capability requests. Project matches still apply. The savings figure sums estimated schema sizes of omitted entries.

**Selection and execution differ by CLI.** Claude receives strict empty configuration for zero selections or strict definitions for selected runnable entries. A selection made entirely of metadata without commands does not activate that strict configuration. Codex turns off every configured server the task did not select and adds the selected runnable ones; servers from Codex plugins are not covered. agy has no per-session switch, so it always loads the servers enabled in its own configuration. Keep secrets in a restricted environment file outside Git. See the [MCP catalog guide](./mcp-catalog.md) for aliases, validation, the environment loader and registration commands.

## Terminal

Conductor runs a real CLI in a persistent tmux session inside the right inspector's **Terminal** tab (use **Expand** / **Narrow** to adjust its width). Switching tasks detaches the embedded view. Return to the task to reconnect while tmux is alive, including after an app restart. You can chat directly inside any subagent terminal and send progress notes back to the Project Lead thread with **Sync to Lead**; `.gate` outcomes and **Mark Done** actions also report back automatically. Tabs show task, provider and model. **Input** flags an inferred prompt, with details on hover. **Exited** marks an ended session. Background prompts can trigger desktop notifications. Check the terminal itself to see what the CLI needs.

| Action | How |
|---|---|
| Enter a multiline request | Use Shift+Enter for the multiline sequence in compatible CLIs, then Enter to submit. Ctrl+C still goes to the CLI. |
| Copy output | Drag to copy through tmux where supported. For a native selection, Option+drag and press ⌘C. With no selection, ⌘C leaves the process alone. Clipboard forwarding accepts bounded UTF-8 writes through OSC 52. |
| Refer to a file | Drop one or more files or images on the terminal. It pastes escaped, space-separated paths at the cursor. Review before submitting. Use the New Task image box for persistent copies. See [file drop](./terminal-file-drop.md). |
| Open a link | Click a detected web URL in terminal output to open it externally. |
| Work outside Kleiber | Click **Open External** or the named terminal button on a live tmux session. **General → External Terminal App** supports iTerm2, Ghostty, Warp and macOS Terminal. Auto checks them in that order. |

If an agent exits, Kleiber reconciles missing or dead tmux panes and can show the last line. An ended session and a completed task are separate states. The stage loads up to 100 recent log entries for the latest session. Interactive logs can contain only session events. When structured Orchestrator output is available, the stage presents agent messages and expandable command rows with exit codes and captured output when present. Click **Raw JSON** to inspect the original entries, then **Formatted** to return. For example, expand a failed test command and read its output before retrying. Keep important decisions in memory.

## Resume and failover

| Goal | Action and result |
|---|---|
| Start clean | Use **Start Agent**. A new brief can still contain the latest saved handoff. |
| Continue after exit | On an open task with an ended session, select Conductor, optionally type “Continue with the tests” without submitting, then click **Resume**. With Auto, Kleiber pins the previous enabled provider even at zero quota. Claude and agy request continuation, Codex requests the last conversation. |
| Change provider after exit | Choose another enabled provider and click **Resume**. Switching starts fresh and uses normal quota checks. |
| Transfer live work | Click **Failover** while a session is running, or **↻ Failover Lead** in the Project Lead header. For tasks, Kleiber seeks another provider, saves a handoff, zeroes the former provider's local five-hour balance and launches a fresh session. For the Project Lead, Kleiber switches the active provider seamlessly using local `MEMORY.md` and `lead-thread.md` (and also fails over automatically if the Lead hits a quota or rate limit). |

Continuation depends on the CLI's saved workspace conversation. If Claude has no saved transcript, Kleiber logs a fresh-start fallback. Check context carefully when several tasks used the same directory. With no eligible alternative, restore capacity or connect another runnable provider. Selection checks quota and runner support before changing the old session, saving a handoff or persisting quota changes. If a replacement launch fails after selection, check the handoff and quota before retrying.

Manual Failover captures bounded pane or log output, Git status and diff statistics when available, and a recent operator note. It applies redaction. Treat the result as private. Files live under `~/.kleiber/handoffs/<project-id>/<task-id>-<reason>-<timestamp>.md`. Long handoffs are referenced by path. Legacy `docs/handoffs/` entries remain a fallback until moved via **Workspace → Migrate handoffs**.

## Parallel work

Kleiber permits one running session per task. For example, launch a test-writing task while a separate documentation task runs. In Git projects Kleiber tries to isolate concurrent work under `~/.kleiber/worktrees/<project-id>/<task-id>` on branch `kleiber/<task-id>`. New subagents launched by the Project Lead get their own worktree even when nothing else is running; a task you already started in the main tree continues there. Resume and Failover try to return to the same worktree. The stage shows `worktree · kleiber/<task-id>` when a session has an isolated tree. Hover over the badge to see its path. Check the working directory and branch before editing. Uncommitted changes elsewhere may be absent.

Without isolation, two Conductors can share a working tree. Heed the warning and split file ownership. An Orchestrator needs exclusive access to a shared workspace. If creating a worktree fails, the same shared rules apply.

Run checks inside the worktree and commit on its branch according to the project's [workflow](./conventions/KLEIBER.md). On cleanup, open tasks or dirty trees are kept. Clean trees with no new commits can be removed with their branches. For committed work Kleiber tries a local fast-forward. If it cannot fast-forward, the branch remains for human integration. Inspect `git worktree list` and `git branch --list 'kleiber/*'` before assuming changes reached the main checkout. A local merge does not publish to a remote.

When **Mark Done**, **Run .gate** or a batch releases a worktree, a notice reports the result and stays until you dismiss it. If the worktree or branch was kept, the notice names both so you can finish the handoff by hand. For example, commit or discard the leftover changes at the reported path, then merge `kleiber/<task-id>`.

## Verification

A task's explicit check takes precedence. Otherwise Kleiber looks for `.gate` at the workspace root, then the legacy `.puerta`. A single command runs directly through the shell. A shebang or multiple commands cause the file to run in full with `sh`. Use a noninteractive check that fails when any essential step fails. A small project with existing test and build scripts could use this `.gate` file.

```sh
#!/bin/sh
set -e
pnpm test
pnpm run build
```

**Run .gate** acts on the selected session in its own workspace or worktree. Wait until the agent has finished editing. Review the command, verdict and last 15 lines of output. Exit code zero passes. A manual failure moves the task to Verification and keeps an active interactive session available. For example, ask the agent to fix a failing CSV test and rerun the gate. Successful closure ends the live terminal and normally appends a milestone to `MEMORY.md`. Worktree verification skips the automatic memory append.

| Action | Who verifies | If no check exists |
|---|---|---|
| Mark Done | You accept the work directly. No gate runs. This also closes the task's live tmux sessions. | Task closes. |
| Start Agent or single Run Autonomous | You choose **Run .gate** after launch. CLI exit alone does not close the task. | Clicking **Run .gate** can still close it as unverified. |
| Run Autonomous Batch | Kleiber verifies completed sessions only. | A missing gate can still close the task and be reported as green. |
| God Mode | Kleiber verifies automatically. Only a passing check in a Git repository permits automatic completion. | Work goes to Verification for human review. Non-code work also needs review after a pass. |

**Use the actual verdict and output as evidence.** Current Done badges can claim a pass for manually closed or imported tasks. The [project conventions](./conventions/KLEIBER.md) call for review when verification is absent. Add a meaningful check before automation and inspect any unverified result, especially after an agent failure or rate limit.

## Batches

Choose **Orchestrator & Insights** for a finite run. For example, choose Atlas, set **Max tasks** to **2** and click **Run Autonomous Batch**. Check the attempted, closed and escalated totals, then inspect each task's verdict and attempt count.

- The size range is 1–5, default 2. Choose a specific project for a strict boundary. **All focused & eligible workspaces** can include parked projects. Focus gets preference, followed by task priority and task ID.
- The batch takes a snapshot of unblocked To Do tasks with completed dependencies in their own project. Newly eligible follow-ups may need another batch. Tasks run sequentially with automatic routing.
- The implementation allows **two attempts total** per task, including failed or rate-limited sessions. Repeated failure records the reason and sends the task to **Decisions**. Resolve it and use **Unblock & Ready** to try again. A launch error can interrupt the batch. If a later launch cannot start, the report preserves prior outcomes and shows why it stopped.
- Check every outcome before relying on the summary. Failed or rate-limited sessions skip verification and cannot close a task on that attempt. The report shows the gate verdict for verified attempts or the session status when verification did not run. For example, if the first provider runs out of quota, the next attempt can use another eligible profile. A completed session with an absent check can still count as a closure. The God Mode project exclusions and Stop All control belong to the continuous scheduler.

## God Mode

Use this for ongoing unattended work while Kleiber runs. It starts **off** on each app launch.

1. Open **God Mode** from the sidebar or palette. In **Projects**, select **Exclude from God Mode** for every workspace that must stay manual. If more than four projects are excluded, **Show excluded** expands the list and **Hide excluded** collapses it. Review **Queued**, including parked projects, and check each project's gate and permissions.
2. Choose **Concurrent sessions** from 1–8, default 2. Actively working manual sessions count toward this limit. Sessions waiting for input or idle at a recognized prompt free a slot while keeping their terminal open. God Mode dispatches at most one of its own tasks per project. For a first trial, leave only one trusted project included and set the limit to 1.
3. Choose **Turn God Mode On**. The scheduler checks periodically for unblocked To Do tasks with finished dependencies in their own project. It favors higher priority, spreads work across projects and then prefers older tasks. Manual drag order does not affect it.
4. Watch **Running** and the sidebar indicator. Rows show elapsed time and the latest activity when available. Click **Live log** to inspect recent formatted entries directly, use **Refresh** to fetch more and **Close** to dismiss the panel. **Open session log** jumps to the task. Hover over the link for an available log path. Rate limits can trigger an automatic switch to another provider. When no eligible quota remains, scheduling can pause and an interrupted task can require input. Check capacity and the waiting list. When quota is restored, use **Re-queue all exhausted** to resolve all open provider-exhaustion requests at once and return the tasks to the queue.
5. Under **Needs input**, read the reason and question. For example, an agent can emit `KLEIBER_NEEDS_INPUT: Which delimiter should I use?`. Enter “Use commas. Quote embedded commas.” and click **Answer & Re-queue**. The next God Mode brief includes the answer. If the task has a live Conductor terminal, choose **Answer & Send** to transmit the reply directly and return the task to In Progress. You can also answer from the task stage. Filter input requests using **All**, **Decisions**, **Gate failed** or **Quota**, expand long questions with **Expand error**, and open the task by clicking its title. **Mark Done** accepts the work directly and clears its open requests. For `KLEIBER_NEEDS_CREDENTIAL:`, configure the credential outside Kleiber and answer with its availability, never its secret value.
6. After two failed gate or launch attempts, expect a human question. For a missing gate or non-code review, inspect the task in its project's **Now** view, review the result and decide whether to mark it done or continue.

### Supervise manual sessions

With God Mode enabled, supervision also inspects running Conductor terminals in included projects. It recognizes active work, questions and idle prompts from Claude, agy and Codex, including background shell activity. Classification is inferred from pane output. After at least 30 seconds from session start, an idle prompt with agent output and no pending question can trigger verification. A green gate in a Git repository closes the task and terminal. A failed gate preserves the terminal and creates a request under **Needs input**. Missing gates and non-code work require human review. If the agent resumes working directly in the terminal, supervision clears its pending blocker. Excluded projects are not automatically supervised.

In **Manual sessions**, inspect **Working**, **Needs input** and **Idle at prompt**, along with **uses slot** or **idle · free**. Click the task or **Open** to return to the terminal, **Run .gate** to verify manually, or **Mark Done** to accept the result. **Suspend** closes that terminal but keeps the task open for **Resume**; **Suspend all idle** does this for every manual session currently marked as not using a slot, including sessions waiting for input. For example, suspend two waiting or idle sessions after recording your instructions, then continue later with Resume. A suspended task has no live terminal to receive a reply.

**Turn God Mode Off** prevents new dispatches and automatic manual supervision and lets existing work finish. **Stop All** disables scheduling and requests termination of God Mode sessions, leaving manual sessions alone. Inspect interrupted files and requeued tasks. Both controls are also available through the palette and menu bar. After an app restart, interrupted autonomous sessions are reconciled as failed and affected in-progress work can return to To Do. Review the queue before enabling again.

## Insights and alerts

**Orchestrator & Insights** shows recorded runs, a first-try pass percentage, estimated MCP tokens saved and per-provider, model and tier results with average durations. Manual gate runs, batch checks and God Mode verification feed local telemetry. Treat the first-try figure cautiously. A pass counts only when the gate really ran and no earlier run of the same task had failed it. Projects without a gate are left out. Records from version 0.2.0 and earlier used a looser rule.

**Analyze Telemetry** looks for project patterns. Two Light or Standard failures can prompt a higher tier. Two successful Deep runs of at most 120 seconds can suggest a lower tier. A repeated failure reason can suggest a memory rule. Read the rationale and proposed change before choosing **Approve** or **Dismiss**. Approval of a memory rule appends a `[Rule]` line to that project's `MEMORY.md`. Approval of a routing recommendation records the decision. Apply the suggested tier yourself on future tasks. For example, choose Standard for routine documentation after reviewing the evidence for a downgrade.

For optional mobile alerts, subscribe your client to a topic on your chosen ntfy server. In **Settings → General**, set the same server URL and topic, then **Save Settings**. The server defaults to `https://ntfy.sh`. Leave the topic blank to disable sending. A nonempty batch can send a summary. God Mode can send review and input notifications, including titles and questions, to the desktop and ntfy. Use a private destination appropriate for that content. Check delivery on your device. For desktop alerts, allow Kleiber notifications in macOS.

## Personalization and updates

- **Settings → Appearance** saves immediately. Select System, Light or Dark, pick a preset or custom accent, search installed fonts and adjust UI size. Independently adjust terminal font, size, line height and color preset. Try **Show all fonts** to expand the list, compare `0O` and `1lI` in the preview and use **Reset to defaults** to undo customization. Running terminals update live.
- Collapse the projects sidebar or agents column into a rail. Click initials to navigate and use the expand button to restore the full panel. Drag a divider, double-click to reset, or focus it and use Left/Right for 16-pixel steps, Shift for 64, Home for minimum and End for maximum. Projects span 180–420 pixels (default 248), agents 240–560 (default 320). Rails are 56 pixels. Widths and collapse choices persist. Search **Reset Column Widths** in the palette to restore both widths.
- Kleiber checks for updates on startup. Use **Settings → Updates → Check for Updates** to retry. When offered, save work and finish unattended sessions before **Download & Restart** or the sidebar **Update to** action. The signed updater installs and restarts the app. If offline, use the sidebar for the installed version. The Updates panel can show a fallback version.

## Troubleshooting

| Symptom | What to check |
|---|---|
| The launch preview never appears | Check provider status, installed binary, enabled profiles and quota. Clear an unsupported override. A failed plan can leave the preparation message visible. |
| A task is missing | Select its destination project, expand parked workspaces and check both Now and Done. Look at import skip counts, task IDs and titles. |
| “Project folder … does not exist” | The folder was moved, renamed or deleted. Move it back, or add the project again from its new location. Kleiber never recreates it or starts an agent without it. |
| A queued task cannot start | Check dependencies in its own project, human decisions, running sessions and worktree availability. Autonomous eligibility resolves dependency codes and task IDs within the task’s own project. |
| A terminal will not reconnect | Check the latest summary. If the pane exited, choose Resume or Start Agent. For garbled text, start a new pane so the UTF-8 fallback takes effect. |
| A check passed but edits are missing | Inspect the actual command, branch, worktree and commit history. Check for retained branches or uncommitted changes before retrying. |

### Where your data lives

By default, `~/.kleiber/config.json` holds local preferences and provider settings. A custom `dataDir` changes the data root on startup. Back up the current data before changing it. Invalid configuration can fall back to defaults. Edit a backup copy of the [example configuration](../config.example.json) and merge only the fields you need. Register workspaces in the wizard.

| Default location | Contents |
|---|---|
| `~/.kleiber/kleiber.db` | SQLite projects, tasks, order, session records, quotas, telemetry, proposals, exclusions and input requests |
| `~/.kleiber/logs/` | Append-only session JSONL files and `god-mode.jsonl` scheduling decisions |
| `~/.kleiber/attachments/`, `~/.kleiber/handoffs/` | Task image copies and Markdown transfers |
| `~/.kleiber/projects/<id>/lead-thread.md` | Provider-agnostic local Markdown Project Lead conversation thread and summary |
| `~/.kleiber/worktrees/`, `~/.kleiber/tmp-mcp/` | Isolated Git checkouts and generated MCP configuration |
| Workspace root | Project conventions, shared memory, optional exported board and synced skill directories |

Keep private paths, session logs and local configuration out of Git. Before sharing an export or log, inspect task text, filenames, tool output and any operator notes. Provider calls, remote clones, update checks, configured tools and optional ntfy alerts can involve external services.

### Implementation references

This manual describes the [desktop controls](../src/presentation/App.tsx), [conversational project workspace](../src/presentation/ProjectWorkspace.tsx), [task views](../src/domain/conductorStage.ts), [importers](../src-tauri/src/infrastructure/importers), [CLI adapters](../src-tauri/src/infrastructure/agents), [Project Lead orchestration](../src-tauri/src/application/lead.rs), [session flow](../src-tauri/src/application/sessions.rs), [verification](../src-tauri/src/application/verification.rs), [batch execution](../src-tauri/src/application/orchestrator.rs) and [God Mode](../src-tauri/src/application/god_mode.rs). The [review import](./review-bugs.json) identifies findings reproduced with test fixtures and those confirmed by code inspection. Native clipboard, file drop, third-party sign-in, notifications and signed installation depend on the local setup. They were not tested in a packaged app for this review.
