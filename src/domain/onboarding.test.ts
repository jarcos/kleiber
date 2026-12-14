import { describe, expect, it } from "vitest";
import type { Project } from "./portfolio";
import {
  deriveFolderNameFromPath,
  deriveRepoNameFromUrl,
  describeConventions,
  extractParentDirectory,
  inferDefaultWorkspacesDir,
  slugifyFolderName,
  suggestTargetPath,
  validateGitRepositoryUrl,
  validateOnboardingForm,
  validateTargetPath,
  workflowChoiceApplies,
  workflowFromChoice,
} from "./onboarding";

describe("onboarding domain helpers", () => {
  it("validates remote Git URLs and derives repository names", () => {
    expect(
      validateGitRepositoryUrl("https://github.com/org/Backoffice"),
    ).toBeNull();
    expect(
      validateGitRepositoryUrl("git@github.com:jarcos/kleiber.git"),
    ).toBeNull();
    expect(
      validateGitRepositoryUrl("ssh://git@gitlab.com/team/service.git"),
    ).toBeNull();

    expect(validateGitRepositoryUrl("   ")).toMatch(/required/i);
    expect(validateGitRepositoryUrl("--upload-pack=evil")).toMatch(/start with '-'/i);
    expect(validateGitRepositoryUrl("https://github.com/")).toMatch(/host and repository/i);
    expect(validateGitRepositoryUrl("ftp://example.com/repo.git")).toMatch(/unsupported protocol/i);
    expect(validateGitRepositoryUrl("not a url")).toMatch(/whitespace/i);
    expect(validateGitRepositoryUrl("just-text")).toMatch(/expected https/i);

    expect(deriveRepoNameFromUrl("https://github.com/org/Backoffice")).toBe(
      "Backoffice",
    );
    expect(
      deriveRepoNameFromUrl("https://github.com/org/backoffice.git/"),
    ).toBe("backoffice");
    expect(deriveRepoNameFromUrl("git@github.com:org/my-service.git")).toBe(
      "my-service",
    );
    expect(deriveRepoNameFromUrl("   ")).toBeNull();
  });

  it("validates target local paths, derives folder names, and suggests default paths", () => {
    expect(validateTargetPath("~/Projects/backoffice")).toBeNull();
    expect(validateTargetPath("/tmp/workspaces/demo")).toBeNull();
    expect(validateTargetPath("  ")).toMatch(/required/i);
    expect(validateTargetPath("/")).toMatch(/subdirectory/i);
    expect(validateTargetPath("~")).toMatch(/subdirectory/i);
    expect(validateTargetPath("~/Projects/../secret")).toMatch(/\.\./);

    expect(deriveFolderNameFromPath("~/Projects/backoffice/")).toBe(
      "backoffice",
    );
    expect(deriveFolderNameFromPath("   ")).toBeNull();

    expect(slugifyFolderName("My Cool App!")).toBe("my-cool-app");
    expect(slugifyFolderName("!!!")).toBe("workspace");
    expect(suggestTargetPath("Backoffice")).toBe("~/Projects/backoffice");
    expect(suggestTargetPath("Backoffice", "~/Sites/")).toBe(
      "~/Sites/backoffice",
    );
  });

  it("validates the complete onboarding form per mode", () => {
    expect(
      validateOnboardingForm({
        mode: "git_clone",
        name: "Backoffice",
        targetPath: "~/Projects/backoffice",
        repositoryUrl: "https://github.com/org/Backoffice",
      }),
    ).toBeNull();

    expect(
      validateOnboardingForm({
        mode: "git_clone",
        name: "Backoffice",
        targetPath: "~/Projects/backoffice",
        repositoryUrl: "",
      }),
    ).toMatch(/required/i);

    expect(
      validateOnboardingForm({
        mode: "local_existing",
        name: "   ",
        targetPath: "~/Projects/backoffice",
        repositoryUrl: "",
      }),
    ).toMatch(/name/i);

    expect(
      validateOnboardingForm({
        mode: "local_new",
        name: "Notes",
        targetPath: "",
        repositoryUrl: "",
      }),
    ).toMatch(/path/i);
  });

  it("infers default workspaces directory from settings or existing portfolio by kind", () => {
    const portfolio: Project[] = [
      {
        id: "p1",
        name: "App A",
        relative_path: "~/Sites/app-a",
        kind: "git_repository",
        phase: "prioritized",
      },
      {
        id: "p2",
        name: "App B",
        relative_path: "~/Sites/app-b/",
        kind: "git_repository",
        phase: "active",
      },
      {
        id: "p3",
        name: "Study Notes",
        relative_path: "~/Docs/Notes/study",
        kind: "non_code_workspace",
        phase: "queue",
      },
    ];

    expect(extractParentDirectory("~/Sites/app-a/")).toBe("~/Sites");
    expect(extractParentDirectory("~/Docs/Notes/study")).toBe("~/Docs/Notes");
    expect(extractParentDirectory("bare")).toBeNull();
    expect(extractParentDirectory("/")).toBeNull();

    // Explicit setting always takes precedence.
    expect(
      inferDefaultWorkspacesDir(portfolio, "git_repository", " ~/Code/ "),
    ).toBe("~/Code");

    // Without explicit setting, infers most common parent for the requested kind.
    expect(inferDefaultWorkspacesDir(portfolio, "git_repository", null)).toBe(
      "~/Sites",
    );
    expect(
      inferDefaultWorkspacesDir(portfolio, "non_code_workspace", null),
    ).toBe("~/Docs/Notes");

    // Falls back to any project's parent if none match the requested kind.
    expect(
      inferDefaultWorkspacesDir(
        portfolio.slice(0, 2),
        "non_code_workspace",
        null,
      ),
    ).toBe("~/Sites");

    // Falls back to ~/Projects when portfolio is empty and setting is unset.
    expect(inferDefaultWorkspacesDir([], "git_repository", null)).toBe(
      "~/Projects",
    );
  });

  it("decides when the Git workflow choice applies and maps it to the request", () => {
    expect(workflowChoiceApplies("git_clone", "non_code_workspace")).toBe(true);
    expect(workflowChoiceApplies("local_new", "git_repository")).toBe(true);
    expect(workflowChoiceApplies("local_new", "non_code_workspace")).toBe(false);
    expect(workflowChoiceApplies("local_existing", "auto")).toBe(true);
    expect(workflowChoiceApplies("local_existing", "non_code_workspace")).toBe(
      false,
    );

    expect(workflowFromChoice("auto", true)).toBeNull();
    expect(workflowFromChoice("trunk", true)).toBe("trunk");
    expect(workflowFromChoice("external", true)).toBe("external");
    expect(workflowFromChoice("external", false)).toBeNull();
  });

  it("describes the KLEIBER.md outcome of an onboarding report", () => {
    expect(
      describeConventions({ conventions_written: true, workflow: "external" }),
    ).toBe("KLEIBER.md written (external workflow)");
    expect(
      describeConventions({ conventions_written: true, workflow: "trunk" }),
    ).toBe("KLEIBER.md written (trunk workflow)");
    expect(
      describeConventions({ conventions_written: true, workflow: null }),
    ).toBe("KLEIBER.md written (non-code workspace)");
    expect(
      describeConventions({ conventions_written: false, workflow: "trunk" }),
    ).toBe("Existing KLEIBER.md preserved");
  });
});
