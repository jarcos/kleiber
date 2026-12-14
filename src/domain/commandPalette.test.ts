import { describe, expect, it } from "vitest";
import { buildPaletteItems, filterPaletteItems } from "./commandPalette";
import type { Project, Task } from "./portfolio";
import type { SessionRecord } from "./session";

describe("commandPalette domain search", () => {
  const projects: Project[] = [
    {
      id: "p1",
      name: "Kleiber Core",
      relative_path: "~/Projects/kleiber",
      kind: "git_repository",
      phase: "prioritized",
    },
  ];
  const tasks: Task[] = [
    {
      id: "t1",
      project_id: "p1",
      external_code: "k1",
      title: "Build Cmd+K palette",
      description: "",
      status: "todo",
      priority: "high",
      complexity: "standard",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    },
    {
      id: "t2",
      project_id: "p1",
      external_code: "k2",
      title: "Completed task",
      description: "",
      status: "done",
      priority: "low",
      complexity: "light",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    },
  ];
  const sessions: SessionRecord[] = [
    {
      id: "s1",
      project_id: "p1",
      task_id: "t1",
      provider_id: "claude-personal",
      provider_name: "Claude Code",
      provider_kind: "claude_cli",
      model: "sonnet",
      effort: "medium",
      mode: "conductor",
      status: "running",
      allowed_mcps: [],
      estimated_mcp_tokens_saved: 38000,
      rtk_enabled: true,
      log_path: "~/.kleiber/logs/s1.jsonl",
      tmux_session: "kleiber-s1",
      command_preview: "claude",
      started_at_unix: 1000,
      finished_at_unix: null,
      exit_code: null,
      output_summary: "Active in tmux",
    },
  ];

  it("builds palette items omitting completed tasks and filters case-insensitively", () => {
    const items = buildPaletteItems(projects, tasks, sessions);
    expect(items.some((i) => i.title.includes("Completed task"))).toBe(false);
    expect(items.some((i) => i.kind === "start_task")).toBe(true);
    expect(items.some((i) => i.kind === "inspect_session")).toBe(true);

    expect(filterPaletteItems(items, "").length).toBeLessThanOrEqual(12);
    expect(filterPaletteItems(items, "palette")).toHaveLength(1);
    expect(filterPaletteItems(items, "claude")).toHaveLength(1);
    expect(filterPaletteItems(items, "nonexistent")).toHaveLength(0);
  });

  it("offers God Mode commands that follow the scheduler state", () => {
    const off = buildPaletteItems(projects, tasks, sessions, null);
    const toggleOn = off.find((i) => i.id === "god-mode-toggle");
    expect(toggleOn?.kind).toBe("god_mode");
    expect(toggleOn?.title).toBe("Turn God Mode on");
    expect(toggleOn?.targetId).toBe("enable");
    expect(off.some((i) => i.id === "god-mode-stop-all")).toBe(false);
    expect(off.some((i) => i.id === "nav-god-mode")).toBe(true);

    const on = buildPaletteItems(projects, tasks, sessions, {
      status: "running",
      enabled: true,
      max_concurrent: 2,
      in_flight: [],
      idle_reason: null,
    });
    expect(on.find((i) => i.id === "god-mode-toggle")?.targetId).toBe("disable");
    const stop = on.find((i) => i.id === "god-mode-stop-all");
    expect(stop?.targetId).toBe("stop_all");
    expect(filterPaletteItems(on, "god mode").length).toBeGreaterThanOrEqual(3);
  });

  it("surfaces keyboard shortcuts next to their commands", () => {
    const items = buildPaletteItems(projects, tasks, sessions);
    const badge = (id: string) => items.find((i) => i.id === id)?.badge;
    expect(badge("proj-p1")).toBe("Project · ⌘1");
    expect(badge("nav-shortcuts")).toBe("⌘/");
    expect(badge("nav-toggle-sidebar")).toBe("⌘B");

    const many = Array.from({ length: 10 }, (_, n) => ({
      ...projects[0]!,
      id: `m${n}`,
    }));
    const numbered = buildPaletteItems(many, [], []);
    expect(numbered.find((i) => i.id === "proj-m9")?.badge).toBe("Project");
  });
});
