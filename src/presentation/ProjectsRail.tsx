import type { ProjectListMetrics, SidebarScope } from "../domain/conductorStage";
import { railInitial } from "../domain/layout";

interface ProjectsRailProps {
  projects: ProjectListMetrics[];
  scope: SidebarScope;
  onSelectScope: (scope: SidebarScope) => void;
  onExpand: () => void;
  onOpenCommandPalette: () => void;
  onOpenRegisterProject: () => void;
  onOpenSettings: () => void;
}

const DOT_COLOR: Record<ProjectListMetrics["dotTone"], string> = {
  amber: "bg-[var(--amber)]",
  blue: "bg-[var(--blue)]",
  green: "bg-[var(--green)]",
  muted: "bg-[var(--ink-ghost)]",
};

const RAIL_BUTTON =
  "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[6px] border border-[var(--border)] bg-[var(--bg-btn)] text-ui-12 text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)]";

/** Collapsed projects sidebar: one initial per project, active one highlighted. */
export function ProjectsRail({
  projects,
  scope,
  onSelectScope,
  onExpand,
  onOpenCommandPalette,
  onOpenRegisterProject,
  onOpenSettings,
}: ProjectsRailProps) {
  return (
    <aside
      aria-label="Projects (collapsed)"
      className="flex h-full min-h-0 flex-col items-center gap-2 overflow-hidden border-r border-[var(--border)] bg-[var(--bg-sidebar)] px-2 py-3.5 select-none"
    >
      <button
        type="button"
        aria-label="Expand projects sidebar"
        title="Expand projects sidebar"
        onClick={onExpand}
        className={RAIL_BUTTON}
      >
        »
      </button>
      <button
        type="button"
        aria-label="Command Palette"
        title="Command Palette (⌘K)"
        onClick={onOpenCommandPalette}
        className={`${RAIL_BUTTON} kleiber-mono text-ui-10h`}
      >
        ⌘K
      </button>

      <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-1 overflow-y-auto py-1">
        {projects.map((item) => {
          const active =
            scope.kind === "project" && scope.projectId === item.project.id;
          return (
            <button
              key={item.project.id}
              type="button"
              aria-label={item.project.name}
              aria-current={active ? "true" : undefined}
              title={item.project.name}
              onClick={() =>
                onSelectScope({ kind: "project", projectId: item.project.id })
              }
              className={`relative inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[6px] border text-ui-12 font-semibold transition ${
                active
                  ? "border-[var(--border-hover)] bg-[var(--bg-active-sidebar)] text-[var(--ink-primary)]"
                  : "border-transparent text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
              }`}
            >
              {railInitial(item.project.name)}
              <span
                aria-hidden="true"
                className={`absolute right-[3px] top-[3px] h-[6px] w-[6px] rounded-full ${DOT_COLOR[item.dotTone]}`}
              />
            </button>
          );
        })}
      </div>

      <button
        type="button"
        aria-label="New project / workspace"
        title="New project / workspace"
        onClick={onOpenRegisterProject}
        className={RAIL_BUTTON}
      >
        +
      </button>
      <button
        type="button"
        aria-label="Settings"
        title="Settings & Subscriptions (⌘,)"
        onClick={onOpenSettings}
        className={RAIL_BUTTON}
      >
        ⚙
      </button>
    </aside>
  );
}
