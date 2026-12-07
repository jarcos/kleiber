import type { Project, Task } from "./portfolio";
import { sessionStatusLabel, type SessionRecord } from "./session";

export type PaletteActionKind =
  | "navigate"
  | "select_project"
  | "start_task"
  | "inspect_session";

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
    id: "nav-cockpit",
    kind: "navigate",
    title: "Go to Cockpit",
    subtitle: "Focus cap, pending decisions, quotas, and model router",
    badge: "View",
    targetId: "cockpit",
  },
  {
    id: "nav-kanban",
    kind: "navigate",
    title: "Go to Unified Kanban",
    subtitle: "6-column board across all projects",
    badge: "View",
    targetId: "kanban",
  },
  {
    id: "nav-sessions",
    kind: "navigate",
    title: "Go to Sessions",
    subtitle: "Live tmux panes, .jsonl logs, failover, and gate verification",
    badge: "View",
    targetId: "sessions",
  },
  {
    id: "nav-portfolio",
    kind: "navigate",
    title: "Go to Portfolio & Memory",
    subtitle: "Manage workspaces, L0 MEMORY.md, and SKILL.md sync",
    badge: "View",
    targetId: "portfolio",
  },
  {
    id: "nav-orchestrator",
    kind: "navigate",
    title: "Go to Orchestrator & Insights",
    subtitle: "Autonomous batch queue, model telemetry, and self-improvement proposals",
    badge: "View",
    targetId: "orchestrator",
  },
];

export function buildPaletteItems(
  projects: Project[],
  tasks: Task[],
  sessions: SessionRecord[],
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
