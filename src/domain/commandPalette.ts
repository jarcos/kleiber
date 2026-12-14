import type { GodModeSnapshot } from "./godMode";
import type { Project, Task } from "./portfolio";
import { sessionStatusLabel, type SessionRecord } from "./session";

export type PaletteActionKind =
  | "navigate"
  | "select_project"
  | "start_task"
  | "inspect_session"
  | "god_mode";

export interface PaletteItem {
  id: string;
  kind: PaletteActionKind;
  title: string;
  subtitle: string;
  badge: string;
  targetId: string;
}

const NAVIGATION_ITEMS: PaletteItem[] = [
  {
    id: "nav-decisions",
    kind: "navigate",
    title: "Go to Decisions",
    subtitle: "Blocked tasks awaiting human decision across all workspaces",
    badge: "Attention",
    targetId: "decisions",
  },
  {
    id: "nav-ready",
    kind: "navigate",
    title: "Go to Ready Queue",
    subtitle: "All ready and in-progress tasks across your portfolio",
    badge: "Attention",
    targetId: "ready",
  },
  {
    id: "nav-god-mode",
    kind: "navigate",
    title: "Go to God Mode",
    subtitle: "Running, queued and waiting autonomous tasks across the portfolio",
    badge: "God Mode",
    targetId: "god_mode",
  },
  {
    id: "nav-insights",
    kind: "navigate",
    title: "Go to Orchestrator & Insights",
    subtitle: "Autonomous batch queue, model telemetry, and self-improvement proposals",
    badge: "Orchestrator",
    targetId: "insights",
  },
  {
    id: "nav-new-workspace",
    kind: "navigate",
    title: "New Project / Workspace",
    subtitle: "Clone a Git repository, connect a local folder, or create a new workspace",
    badge: "New",
    targetId: "new_workspace",
  },
  {
    id: "nav-settings",
    kind: "navigate",
    title: "Open Settings (Theme & Subscriptions)",
    subtitle: "Switch Dark/Light/System theme, connect or disconnect AI providers",
    badge: "⌘,",
    targetId: "settings",
  },
  {
    id: "nav-shortcuts",
    kind: "navigate",
    title: "Keyboard Shortcuts",
    subtitle: "Reference of every global shortcut",
    badge: "⌘/",
    targetId: "shortcuts",
  },
  {
    id: "nav-toggle-sidebar",
    kind: "navigate",
    title: "Toggle Sidebar",
    subtitle: "Show or hide the project sidebar",
    badge: "⌘B",
    targetId: "toggle_sidebar",
  },
];

function buildGodModeItems(godMode: GodModeSnapshot | null): PaletteItem[] {
  const enabled = godMode?.enabled ?? false;
  const items: PaletteItem[] = [
    {
      id: "god-mode-toggle",
      kind: "god_mode",
      title: enabled ? "Turn God Mode off" : "Turn God Mode on",
      subtitle: enabled
        ? "Stop new autonomous launches; running tasks finish"
        : "Run ready tasks across the portfolio unattended",
      badge: "God Mode",
      targetId: enabled ? "disable" : "enable",
    },
  ];
  if (enabled || (godMode?.in_flight.length ?? 0) > 0) {
    items.push({
      id: "god-mode-stop-all",
      kind: "god_mode",
      title: "Stop all God Mode sessions",
      subtitle: "Kill switch: turn God Mode off and terminate its sessions",
      badge: "God Mode",
      targetId: "stop_all",
    });
  }
  return items;
}

/** `projects` come in sidebar order, which is what ⌘1–⌘9 follow. */
export function buildPaletteItems(
  projects: Project[],
  tasks: Task[],
  sessions: SessionRecord[],
  godMode: GodModeSnapshot | null = null,
): PaletteItem[] {
  const projectMap = new Map(projects.map((p) => [p.id, p.name]));

  const projectItems: PaletteItem[] = projects.map((project, index) => ({
    id: `proj-${project.id}`,
    kind: "select_project",
    title: project.name,
    subtitle: project.relative_path,
    badge: index < 9 ? `Project · ⌘${index + 1}` : "Project",
    targetId: project.id,
  }));

  const taskItems: PaletteItem[] = tasks
    .filter((task) => task.status !== "done")
    .map((task) => ({
      id: `task-${task.id}`,
      kind: "start_task",
      title: `Start: ${task.title}`,
      subtitle: `${projectMap.get(task.project_id) ?? task.project_id} · ${task.status}`,
      badge: "Task",
      targetId: task.id,
    }));

  const sessionItems: PaletteItem[] = sessions.map((session) => ({
    id: `sess-${session.id}`,
    kind: "inspect_session",
    title: `${session.provider_name} (${session.model})`,
    subtitle: session.output_summary,
    badge: sessionStatusLabel(session.status),
    targetId: session.id,
  }));

  return [
    ...buildGodModeItems(godMode),
    ...NAVIGATION_ITEMS,
    ...projectItems,
    ...taskItems,
    ...sessionItems,
  ];
}

export function filterPaletteItems(
  items: PaletteItem[],
  query: string,
): PaletteItem[] {
  const needle = query.trim().toLowerCase();
  if (!needle) {
    return items.slice(0, 12);
  }
  return items
    .filter((item) => {
      const haystack =
        `${item.title} ${item.subtitle} ${item.badge}`.toLowerCase();
      return haystack.includes(needle);
    })
    .slice(0, 12);
}
