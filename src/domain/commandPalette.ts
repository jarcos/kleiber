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
    title: "Go to Inbox",
    subtitle: "Decisions, failed gates and quota pauses across all workspaces",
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
    title: "Go to Autopilot",
    subtitle:
      "God Mode: running, queued and waiting autonomous tasks across the portfolio",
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
  {
    id: "nav-toggle-projects-rail",
    kind: "navigate",
    title: "Collapse / Expand Projects Sidebar",
    subtitle: "Shrink the projects sidebar into a rail of project initials",
    badge: "Layout",
    targetId: "toggle_projects_rail",
  },
  {
    id: "nav-toggle-agents-rail",
    kind: "navigate",
    title: "Collapse / Expand Agents Column",
    subtitle: "Shrink the agents column into a rail of agent avatars",
    badge: "Layout",
    targetId: "toggle_agents_rail",
  },
  {
    id: "nav-reset-layout",
    kind: "navigate",
    title: "Reset Column Widths",
    subtitle: "Restore the default width of the projects sidebar and agents column",
    badge: "Layout",
    targetId: "reset_layout",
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

export function buildPaletteItems(
  projects: Project[],
  tasks: Task[],
  sessions: SessionRecord[],
  godMode: GodModeSnapshot | null = null,
): PaletteItem[] {
  const projectMap = new Map(projects.map((p) => [p.id, p.name]));

  const projectItems: PaletteItem[] = projects.map((project) => ({
    id: `proj-${project.id}`,
    kind: "select_project",
    title: project.name,
    subtitle: project.relative_path,
    badge: "Project",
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
