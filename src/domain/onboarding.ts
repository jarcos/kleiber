import type { Project, ProjectKind, ProjectPhase } from "./portfolio";

export type OnboardingMode = "git_clone" | "local_existing" | "local_new";

export type OnboardingStage =
  | "validating"
  | "provisioning"
  | "analyzing"
  | "persisting"
  | "bootstrapping"
  | "completed";

export type OnboardingStepStatus = "completed" | "skipped";

/** How work reaches a Git project's history, recorded in its `KLEIBER.md`. */
export type WorkflowProfile = "trunk" | "external";

/** Wizard choice: let Kleiber infer the workflow, or force one. */
export type WorkflowChoice = "auto" | WorkflowProfile;

export interface OnboardingRequest {
  id?: string | null;
  mode: OnboardingMode;
  name: string;
  target_path: string;
  repository_url?: string | null;
  kind?: ProjectKind | null;
  init_git: boolean;
  phase: ProjectPhase;
  bootstrap_memory: boolean;
  workflow?: WorkflowProfile | null;
}

export interface OnboardingProgressEvent {
  stage: OnboardingStage;
  message: string;
  step_index: number;
  total_steps: number;
}

export interface OnboardingStepResult {
  stage: OnboardingStage;
  label: string;
  status: OnboardingStepStatus;
  detail: string;
}

export interface WorkspaceAnalysis {
  detected_kind: ProjectKind;
  is_git_repo: boolean;
  summary: string | null;
  stack: string[];
  manifests: string[];
  git_branch: string | null;
  git_remote: string | null;
  gate_command: string | null;
  pointers: string[];
  has_readme: boolean;
  has_memory_md: boolean;
  has_agents_md: boolean;
}

export interface OnboardingReport {
  project: Project;
  analysis: WorkspaceAnalysis;
  memory_bootstrapped: boolean;
  workflow: WorkflowProfile | null;
  conventions_written: boolean;
  steps: OnboardingStepResult[];
}

/** The Git workflow only matters for Git projects; non-code workspaces have none. */
export function workflowChoiceApplies(
  mode: OnboardingMode,
  kind: ProjectKind | "auto",
): boolean {
  return mode === "git_clone" || kind !== "non_code_workspace";
}

/** Maps the wizard choice to the request: `null` lets the backend infer it. */
export function workflowFromChoice(
  choice: WorkflowChoice,
  applies: boolean,
): WorkflowProfile | null {
  return applies && choice !== "auto" ? choice : null;
}

export function describeConventions(
  report: Pick<OnboardingReport, "conventions_written" | "workflow">,
): string {
  if (!report.conventions_written) {
    return "Existing KLEIBER.md preserved";
  }
  const profile = report.workflow
    ? `${report.workflow} workflow`
    : "non-code workspace";
  return `KLEIBER.md written (${profile})`;
}

export function validateGitRepositoryUrl(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return "Repository URL is required when cloning a Git repository.";
  }
  if (trimmed.startsWith("-")) {
    return "Repository URL must not start with '-'.";
  }
  if (/[\s\p{Cc}]/u.test(trimmed)) {
    return "Repository URL must not contain whitespace or control characters.";
  }

  const schemeIdx = trimmed.indexOf("://");
  if (schemeIdx >= 0) {
    const scheme = trimmed.slice(0, schemeIdx);
    if (!["https", "http", "ssh", "git"].includes(scheme)) {
      return `Unsupported protocol '${scheme}://'; use https://, ssh://, git://, or git@host:owner/repo.`;
    }
    const rest = trimmed.slice(schemeIdx + 3);
    const slashIdx = rest.indexOf("/");
    if (slashIdx <= 0) {
      return "Repository URL must include both host and repository path.";
    }
    const path = rest.slice(slashIdx + 1).replace(/\/+$/, "");
    if (!path) {
      return "Repository URL must include both host and repository path.";
    }
    return null;
  }

  const colonIdx = trimmed.indexOf(":");
  if (colonIdx > 0) {
    const userHost = trimmed.slice(0, colonIdx);
    const path = trimmed.slice(colonIdx + 1).replace(/\/+$/, "");
    const atIdx = userHost.indexOf("@");
    if (atIdx > 0 && atIdx < userHost.length - 1 && path.length > 0) {
      return null;
    }
  }

  return "Expected https://host/owner/repo or git@host:owner/repo.git.";
}

export function deriveRepoNameFromUrl(raw: string): string | null {
  const trimmed = raw.trim().replace(/\/+$/, "");
  if (!trimmed) return null;
  const parts = trimmed.split(/[/:]/);
  const tail = parts[parts.length - 1] ?? "";
  const clean = tail.endsWith(".git") ? tail.slice(0, -4) : tail;
  return clean.trim() || null;
}

export function validateTargetPath(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return "Target local path is required.";
  }
  if (/[\0\r\n]/.test(trimmed)) {
    return "Target local path contains invalid control characters.";
  }
  const normalized = trimmed.replace(/\/+$/, "");
  if (!normalized || ["~", ".", ".."].includes(normalized)) {
    return "Choose a dedicated project subdirectory rather than root or home.";
  }
  if (normalized.split(/[/\\]/).some((seg) => seg === "..")) {
    return "Target local path must not contain '..' traversal segments.";
  }
  return null;
}

export function deriveFolderNameFromPath(raw: string): string | null {
  const trimmed = raw.trim().replace(/[/\\]+$/, "");
  if (!trimmed) return null;
  const segments = trimmed.split(/[/\\]/);
  const tail = (segments[segments.length - 1] ?? "").trim();
  if (!tail || tail === "~") return null;
  return tail;
}

export function slugifyFolderName(name: string): string {
  const slug = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug || "workspace";
}

export function extractParentDirectory(raw: string): string | null {
  const trimmed = raw.trim().replace(/[/\\]+$/, "");
  if (!trimmed) return null;
  const lastSlash = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  if (lastSlash <= 0) return null;
  const parent = trimmed.slice(0, lastSlash).trim();
  return parent || null;
}

function mostFrequentParent(projects: Project[]): string | null {
  const counts = new Map<string, number>();
  for (const project of projects) {
    const parent = extractParentDirectory(project.relative_path);
    if (!parent) continue;
    counts.set(parent, (counts.get(parent) ?? 0) + 1);
  }
  let best: string | null = null;
  let bestCount = 0;
  for (const [dir, count] of counts.entries()) {
    if (count > bestCount) {
      best = dir;
      bestCount = count;
    }
  }
  return best;
}

export function inferDefaultWorkspacesDir(
  projects: Project[],
  targetKind: ProjectKind,
  configuredDir?: string | null,
): string {
  const explicit = configuredDir?.trim().replace(/[/\\]+$/, "");
  if (explicit) {
    return explicit;
  }
  const byKind = mostFrequentParent(
    projects.filter((p) => p.kind === targetKind),
  );
  if (byKind) {
    return byKind;
  }
  return mostFrequentParent(projects) ?? "~/Projects";
}

export function suggestTargetPath(
  name: string,
  baseDir = "~/Projects",
): string {
  const cleanBase = baseDir.trim().replace(/\/+$/, "") || "~/Projects";
  return `${cleanBase}/${slugifyFolderName(name)}`;
}

export interface OnboardingFormInput {
  mode: OnboardingMode;
  name: string;
  targetPath: string;
  repositoryUrl: string;
}

export function validateOnboardingForm(
  input: OnboardingFormInput,
): string | null {
  if (!input.name.trim()) {
    return "Project name is required.";
  }
  const pathErr = validateTargetPath(input.targetPath);
  if (pathErr) {
    return pathErr;
  }
  if (input.mode === "git_clone") {
    return validateGitRepositoryUrl(input.repositoryUrl);
  }
  return null;
}
