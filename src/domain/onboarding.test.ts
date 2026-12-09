import { describe, expect, it } from "vitest";
import {
  deriveFolderNameFromPath,
  deriveRepoNameFromUrl,
  slugifyFolderName,
  suggestTargetPath,
  validateGitRepositoryUrl,
  validateOnboardingForm,
  validateTargetPath,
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
});
