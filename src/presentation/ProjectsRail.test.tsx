import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ProjectListMetrics } from "../domain/conductorStage";
import type { Project } from "../domain/portfolio";
import { ProjectsRail } from "./ProjectsRail";

function metrics(id: string, name: string): ProjectListMetrics {
  return {
    project: { id, name } as Project,
    openCount: 1,
    blockedCount: 0,
    runningCount: 0,
    dotTone: "green",
  };
}

function setup(scope: Parameters<typeof ProjectsRail>[0]["scope"]) {
  const props = {
    projects: [metrics("p1", "kleiber"), metrics("p2", "Orbit")],
    scope,
    onSelectScope: vi.fn(),
    onExpand: vi.fn(),
    onOpenCommandPalette: vi.fn(),
    onOpenRegisterProject: vi.fn(),
    onOpenSettings: vi.fn(),
  };
  render(<ProjectsRail {...props} />);
  return props;
}

describe("ProjectsRail", () => {
  it("shows one initial per project with the full name as tooltip", () => {
    setup({ kind: "ready" });
    const kleiber = screen.getByRole("button", { name: "kleiber" });
    expect(kleiber).toHaveTextContent("K");
    expect(kleiber).toHaveAttribute("title", "kleiber");
    expect(screen.getByRole("button", { name: "Orbit" })).toHaveTextContent(
      "O",
    );
  });

  it("highlights only the active project", () => {
    setup({ kind: "project", projectId: "p2" });
    expect(screen.getByRole("button", { name: "Orbit" })).toHaveAttribute(
      "aria-current",
      "true",
    );
    expect(screen.getByRole("button", { name: "kleiber" })).not.toHaveAttribute(
      "aria-current",
    );
  });

  it("switches project and exposes the shell actions", async () => {
    const user = userEvent.setup();
    const props = setup({ kind: "ready" });
    await user.click(screen.getByRole("button", { name: "Orbit" }));
    expect(props.onSelectScope).toHaveBeenCalledWith({
      kind: "project",
      projectId: "p2",
    });
    await user.click(
      screen.getByRole("button", { name: "Expand projects sidebar" }),
    );
    await user.click(screen.getByRole("button", { name: "Command Palette" }));
    await user.click(
      screen.getByRole("button", { name: "New project / workspace" }),
    );
    await user.click(screen.getByRole("button", { name: "Settings" }));
    expect(props.onExpand).toHaveBeenCalled();
    expect(props.onOpenCommandPalette).toHaveBeenCalled();
    expect(props.onOpenRegisterProject).toHaveBeenCalled();
    expect(props.onOpenSettings).toHaveBeenCalled();
  });
});
