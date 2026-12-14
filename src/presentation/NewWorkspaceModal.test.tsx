import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type {
  OnboardingProgressEvent,
  OnboardingReport,
  OnboardingRequest,
} from "../domain/onboarding";
import { NewWorkspaceModal } from "./NewWorkspaceModal";

function sampleReport(overrides?: Partial<OnboardingReport>): OnboardingReport {
  return {
    project: {
      id: "backoffice",
      name: "Backoffice",
      relative_path: "~/Projects/backoffice",
      kind: "git_repository",
      phase: "active",
    },
    analysis: {
      detected_kind: "git_repository",
      is_git_repo: true,
      summary: "Operations backoffice web application.",
      stack: ["TypeScript", "React", "Next.js"],
      manifests: ["package.json", "tsconfig.json"],
      git_branch: "main",
      git_remote: "https://github.com/org/Backoffice",
      gate_command: "sh .gate",
      pointers: ["README.md", "AGENTS.md"],
      has_readme: true,
      has_memory_md: true,
      has_agents_md: true,
    },
    memory_bootstrapped: true,
    workflow: "external",
    conventions_written: true,
    steps: [
      {
        stage: "validating",
        label: "Validate workspace settings",
        status: "completed",
        detail: "Validated 'Backoffice'",
      },
      {
        stage: "provisioning",
        label: "Clone Git repository",
        status: "completed",
        detail: "Cloned into ~/Projects/backoffice",
      },
      {
        stage: "analyzing",
        label: "Analyze repository structure",
        status: "completed",
        detail: "Detected stack: TypeScript, React, Next.js",
      },
      {
        stage: "bootstrapping",
        label: "Bootstrap MEMORY.md",
        status: "completed",
        detail: "Created MEMORY.md (24 lines)",
      },
    ],
    ...overrides,
  };
}

describe("NewWorkspaceModal", () => {
  it("auto-fills name & path from Git URL, displays live progress, shows analysis summary, and opens workspace", async () => {
    const user = userEvent.setup();
    let emitProgress: ((ev: OnboardingProgressEvent) => void) | null = null;
    let resolveOnboard!: (report: OnboardingReport) => void;
    const onOnboard = vi.fn(
      (_req: OnboardingRequest) =>
        new Promise<OnboardingReport>((resolve) => {
          resolveOnboard = resolve;
        }),
    );
    const onPickDirectory = vi.fn().mockResolvedValue("~/Sites");
    const onSubscribeProgress = vi.fn(async (handler) => {
      emitProgress = handler;
      return vi.fn();
    });
    const onOpenProject = vi.fn();
    const onClose = vi.fn();

    render(
      <NewWorkspaceModal
        onOnboard={onOnboard}
        onPickDirectory={onPickDirectory}
        onSubscribeProgress={onSubscribeProgress}
        onOpenProject={onOpenProject}
        onClose={onClose}
      />,
    );

    await user.type(
      screen.getByLabelText("Git repository URL"),
      "https://github.com/org/Backoffice",
    );

    expect(screen.getByLabelText("Workspace name")).toHaveValue("Backoffice");
    expect(screen.getByLabelText("Target local path")).toHaveValue(
      "~/Projects/backoffice",
    );

    // Picking a parent folder appends the project slug cleanly.
    await user.click(screen.getByRole("button", { name: "Browse..." }));
    expect(screen.getByLabelText("Target local path")).toHaveValue(
      "~/Sites/backoffice",
    );

    await user.selectOptions(screen.getByLabelText("Initial phase"), "active");
    await user.click(
      screen.getByRole("button", { name: "Clone & Analyze Workspace" }),
    );

    expect(onOnboard).toHaveBeenCalledWith({
      mode: "git_clone",
      name: "Backoffice",
      target_path: "~/Sites/backoffice",
      repository_url: "https://github.com/org/Backoffice",
      kind: "git_repository",
      init_git: false,
      phase: "active",
      bootstrap_memory: true,
      workflow: null,
    });

    await waitFor(() => expect(emitProgress).not.toBeNull());
    act(() => {
      emitProgress?.({
        stage: "provisioning",
        message: "Cloning https://github.com/org/Backoffice...",
        step_index: 2,
        total_steps: 5,
      });
    });
    expect(
      screen.getByText(/Cloning https:\/\/github\.com\/org\/Backoffice/),
    ).toBeInTheDocument();

    act(() => {
      resolveOnboard(sampleReport());
    });

    expect(await screen.findByText("Workspace Ready")).toBeInTheDocument();
    expect(
      screen.getByText("Operations backoffice web application."),
    ).toBeInTheDocument();
    expect(screen.getByText("TypeScript")).toBeInTheDocument();
    expect(screen.getByText("Next.js")).toBeInTheDocument();
    expect(screen.getByText("MEMORY.md bootstrapped")).toBeInTheDocument();
    expect(
      screen.getByText("KLEIBER.md written (external workflow)"),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Open Workspace" }));
    expect(onOpenProject).toHaveBeenCalledWith("backoffice");
    expect(onClose).toHaveBeenCalled();
  });

  it("supports Local Folder and New Local Workspace modes with validation and backend error reporting", async () => {
    const user = userEvent.setup();
    const onOnboard = vi
      .fn()
      .mockRejectedValueOnce(new Error("target directory is not empty"))
      .mockResolvedValueOnce(
        sampleReport({
          project: {
            id: "research-notes",
            name: "Research Notes",
            relative_path: "~/Docs/research-notes",
            kind: "non_code_workspace",
            phase: "queue",
          },
          analysis: {
            detected_kind: "non_code_workspace",
            is_git_repo: false,
            summary: null,
            stack: [],
            manifests: [],
            git_branch: null,
            git_remote: null,
            gate_command: null,
            pointers: [],
            has_readme: false,
            has_memory_md: false,
            has_agents_md: false,
          },
          memory_bootstrapped: false,
          workflow: null,
          conventions_written: true,
          steps: [
            {
              stage: "bootstrapping",
              label: "Bootstrap MEMORY.md",
              status: "skipped",
              detail: "Skipped by user preference",
            },
          ],
        }),
      );
    const onPickDirectory = vi.fn().mockResolvedValue("~/Docs/existing-notes");

    render(
      <NewWorkspaceModal
        onOnboard={onOnboard}
        onPickDirectory={onPickDirectory}
        onSubscribeProgress={vi.fn().mockResolvedValue(vi.fn())}
        onOpenProject={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    // Submitting invalid empty Git form shows inline validation error without calling backend.
    await user.click(
      screen.getByRole("button", { name: "Clone & Analyze Workspace" }),
    );
    expect(screen.getByRole("alert")).toHaveTextContent(/name is required/i);
    expect(onOnboard).not.toHaveBeenCalled();

    // Switch to Local Folder mode and pick a directory.
    await user.click(screen.getByRole("button", { name: "Local Folder" }));
    await user.click(screen.getByRole("button", { name: "Browse..." }));
    expect(screen.getByLabelText("Target local path")).toHaveValue(
      "~/Docs/existing-notes",
    );
    expect(screen.getByLabelText("Workspace name")).toHaveValue(
      "existing-notes",
    );

    // The Git workflow can be forced instead of inferred.
    expect(screen.getByLabelText("Git workflow")).toHaveValue("auto");
    await user.selectOptions(screen.getByLabelText("Git workflow"), "trunk");

    // Backend error displays inline alert and preserves inputs.
    await user.click(
      screen.getByRole("button", { name: "Connect & Analyze Workspace" }),
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "target directory is not empty",
    );
    expect(onOnboard).toHaveBeenLastCalledWith(
      expect.objectContaining({ mode: "local_existing", workflow: "trunk" }),
    );

    // Switch to New Local Workspace mode, create non-code workspace without MEMORY.md bootstrap.
    await user.click(screen.getByRole("button", { name: "New Local" }));
    const nameInput = screen.getByLabelText("Workspace name");
    await user.clear(nameInput);
    await user.type(nameInput, "Research Notes");
    await user.selectOptions(
      screen.getByLabelText("Workspace kind"),
      "non_code_workspace",
    );
    expect(screen.queryByLabelText("Git workflow")).toBeNull();
    await user.click(screen.getByLabelText("Bootstrap MEMORY.md"));
    await user.click(screen.getByRole("button", { name: "Create Workspace" }));

    expect(await screen.findByText("Workspace Ready")).toBeInTheDocument();
    expect(onOnboard).toHaveBeenLastCalledWith(
      expect.objectContaining({
        mode: "local_new",
        name: "Research Notes",
        kind: "non_code_workspace",
        init_git: false,
        bootstrap_memory: false,
        workflow: null,
      }),
    );
  });

  it("suggests target path using existing portfolio directory or configured defaultWorkspacesDir", async () => {
    const user = userEvent.setup();
    const { rerender } = render(
      <NewWorkspaceModal
        projects={[
          {
            id: "p1",
            name: "Existing App",
            relative_path: "~/Sites/existing-app",
            kind: "git_repository",
            phase: "prioritized",
          },
        ]}
        onOnboard={vi.fn().mockResolvedValue(sampleReport())}
        onPickDirectory={vi.fn().mockResolvedValue(null)}
        onSubscribeProgress={vi.fn().mockResolvedValue(vi.fn())}
        onOpenProject={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    await user.type(
      screen.getByLabelText("Git repository URL"),
      "https://github.com/org/Backoffice",
    );
    expect(screen.getByLabelText("Target local path")).toHaveValue(
      "~/Sites/backoffice",
    );

    rerender(
      <NewWorkspaceModal
        defaultWorkspacesDir="~/Code"
        onOnboard={vi.fn().mockResolvedValue(sampleReport())}
        onPickDirectory={vi.fn().mockResolvedValue(null)}
        onSubscribeProgress={vi.fn().mockResolvedValue(vi.fn())}
        onOpenProject={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const urlInput = screen.getByLabelText("Git repository URL");
    await user.clear(urlInput);
    await user.type(urlInput, "https://github.com/org/Portal");
    expect(screen.getByLabelText("Target local path")).toHaveValue(
      "~/Code/portal",
    );
  });
});
