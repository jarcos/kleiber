import { useEffect, useState, type FormEvent } from "react";
import {
  deriveFolderNameFromPath,
  deriveRepoNameFromUrl,
  describeConventions,
  inferDefaultWorkspacesDir,
  slugifyFolderName,
  suggestTargetPath,
  validateOnboardingForm,
  workflowChoiceApplies,
  workflowFromChoice,
  type OnboardingMode,
  type OnboardingProgressEvent,
  type OnboardingReport,
  type OnboardingRequest,
  type WorkflowChoice,
} from "../domain/onboarding";
import {
  phaseLabel,
  PROJECT_PHASES,
  projectKindLabel,
  type Project,
  type ProjectKind,
  type ProjectPhase,
} from "../domain/portfolio";
import { extractErrorMessage } from "../domain/session";
import { Spinner } from "./Spinner";

interface NewWorkspaceModalProps {
  projects?: Project[];
  defaultWorkspacesDir?: string | null;
  onOnboard: (request: OnboardingRequest) => Promise<OnboardingReport>;
  onPickDirectory: () => Promise<string | null>;
  onSubscribeProgress: (
    handler: (event: OnboardingProgressEvent) => void,
  ) => Promise<() => void>;
  onOpenProject: (projectId: string) => void;
  onClose: () => void;
}

const MODE_TABS: { id: OnboardingMode; label: string; hint: string }[] = [
  {
    id: "git_clone",
    label: "Clone Git Repo",
    hint: "Clone a remote GitHub, GitLab, or SSH repository into a local workspace and analyze its structure.",
  },
  {
    id: "local_existing",
    label: "Local Folder",
    hint: "Connect an existing local repository or non-code folder and inspect its stack and documentation.",
  },
  {
    id: "local_new",
    label: "New Local",
    hint: "Create a fresh local workspace directory with optional Git initialization and MEMORY.md.",
  },
];

export function NewWorkspaceModal({
  projects = [],
  defaultWorkspacesDir = null,
  onOnboard,
  onPickDirectory,
  onSubscribeProgress,
  onOpenProject,
  onClose,
}: NewWorkspaceModalProps) {
  const [mode, setMode] = useState<OnboardingMode>("git_clone");
  const [repositoryUrl, setRepositoryUrl] = useState("");
  const [name, setName] = useState("");
  const [targetPath, setTargetPath] = useState("");
  const [nameTouched, setNameTouched] = useState(false);
  const [pathTouched, setPathTouched] = useState(false);

  const [existingKind, setExistingKind] = useState<"auto" | ProjectKind>(
    "auto",
  );
  const [newKind, setNewKind] = useState<ProjectKind>("git_repository");
  const [phase, setPhase] = useState<ProjectPhase>("queue");
  const [bootstrapMemory, setBootstrapMemory] = useState(true);
  const [workflowChoice, setWorkflowChoice] = useState<WorkflowChoice>("auto");

  const [pickingDir, setPickingDir] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [progress, setProgress] = useState<OnboardingProgressEvent | null>(
    null,
  );
  const [formError, setFormError] = useState<string | null>(null);
  const [report, setReport] = useState<OnboardingReport | null>(null);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void onSubscribeProgress((event) => {
      if (active) {
        setProgress(event);
      }
    })
      .then((stop) => {
        if (active) {
          unlisten = stop;
        } else {
          stop();
        }
      })
      .catch(() => {});

    return () => {
      active = false;
      unlisten?.();
    };
  }, [onSubscribeProgress]);

  function handleModeChange(nextMode: OnboardingMode) {
    if (submitting) return;
    setMode(nextMode);
    setFormError(null);
  }

  const activeKind: ProjectKind =
    mode === "local_new" ? newKind : "git_repository";
  const defaultBaseDir = inferDefaultWorkspacesDir(
    projects,
    activeKind,
    defaultWorkspacesDir,
  );

  function handleRepositoryUrlChange(nextUrl: string) {
    setRepositoryUrl(nextUrl);
    setFormError(null);
    const derived = deriveRepoNameFromUrl(nextUrl);
    if (derived) {
      if (!nameTouched) {
        setName(derived);
      }
      if (!pathTouched) {
        setTargetPath(suggestTargetPath(derived, defaultBaseDir));
      }
    }
  }

  function handleNameChange(nextName: string) {
    setName(nextName);
    setNameTouched(nextName.trim().length > 0);
    setFormError(null);
    if (mode === "local_new" && !pathTouched && nextName.trim()) {
      setTargetPath(suggestTargetPath(nextName, defaultBaseDir));
    }
  }

  function handleTargetPathChange(nextPath: string) {
    setTargetPath(nextPath);
    setPathTouched(nextPath.trim().length > 0);
    setFormError(null);
    if (mode === "local_existing" && !nameTouched) {
      const derived = deriveFolderNameFromPath(nextPath);
      if (derived) {
        setName(derived);
      }
    }
  }

  async function handleBrowseDirectory() {
    if (submitting || pickingDir) return;
    setPickingDir(true);
    setFormError(null);
    try {
      const picked = await onPickDirectory();
      if (!picked) return;
      const cleanPicked = picked.trim().replace(/\/+$/, "");
      if (mode === "local_existing") {
        setTargetPath(cleanPicked);
        setPathTouched(true);
        if (!nameTouched) {
          const derived = deriveFolderNameFromPath(cleanPicked);
          if (derived) setName(derived);
        }
      } else {
        const folderSlug = name.trim() ? slugifyFolderName(name) : null;
        const alreadyEndsWithSlug =
          folderSlug &&
          cleanPicked.toLowerCase().endsWith(`/${folderSlug.toLowerCase()}`);
        const resolved =
          folderSlug && !alreadyEndsWithSlug
            ? `${cleanPicked}/${folderSlug}`
            : cleanPicked;
        setTargetPath(resolved);
        setPathTouched(true);
      }
    } catch (err: unknown) {
      setFormError(extractErrorMessage(err, "Failed to open folder picker"));
    } finally {
      setPickingDir(false);
    }
  }

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (submitting) return;

    const validationError = validateOnboardingForm({
      mode,
      name,
      targetPath,
      repositoryUrl,
    });
    if (validationError) {
      setFormError(validationError);
      return;
    }

    setFormError(null);
    setSubmitting(true);
    setProgress({
      stage: "validating",
      message: "Preparing workspace setup...",
      step_index: 1,
      total_steps: 5,
    });

    const request: OnboardingRequest = {
      mode,
      name: name.trim(),
      target_path: targetPath.trim(),
      repository_url: mode === "git_clone" ? repositoryUrl.trim() : null,
      kind:
        mode === "git_clone"
          ? "git_repository"
          : mode === "local_new"
            ? newKind
            : existingKind === "auto"
              ? null
              : existingKind,
      init_git: mode === "local_new" && newKind === "git_repository",
      phase,
      bootstrap_memory: bootstrapMemory,
      workflow: workflowFromChoice(workflowChoice, workflowApplies),
    };

    try {
      const result = await onOnboard(request);
      setReport(result);
    } catch (err: unknown) {
      setFormError(extractErrorMessage(err, "Workspace setup failed"));
    } finally {
      setSubmitting(false);
    }
  }

  const workflowApplies = workflowChoiceApplies(
    mode,
    mode === "local_new" ? newKind : existingKind,
  );

  const activeTabHint =
    MODE_TABS.find((t) => t.id === mode)?.hint ?? "";

  const submitLabel =
    mode === "git_clone"
      ? "Clone & Analyze Workspace"
      : mode === "local_existing"
        ? "Connect & Analyze Workspace"
        : "Create Workspace";

  const progressPct = progress
    ? Math.min(
        100,
        Math.round((progress.step_index / Math.max(1, progress.total_steps)) * 100),
      )
    : 20;

  return (
    <div
      role="dialog"
      aria-label="New Project / Workspace"
      className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/55 px-4 pt-16"
    >
      <div className="mb-12 w-full max-w-xl space-y-4 rounded-[10px] border border-[var(--border-hover)] bg-[var(--bg-emblem)] p-5 shadow-2xl">
        <div className="flex items-start justify-between gap-2 border-b border-[var(--border)] pb-3">
          <div>
            <h2 className="text-ui-14 font-semibold text-[var(--ink-primary)]">
              {report ? "Workspace Ready" : "New Project / Workspace"}
            </h2>
            <p className="mt-0.5 text-ui-11 text-[var(--ink-muted)]">
              {report
                ? `${report.project.name} has been analyzed and added to your portfolio.`
                : activeTabHint}
            </p>
          </div>
          <button
            type="button"
            disabled={submitting}
            onClick={onClose}
            className="rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-11 text-[var(--ink-body)] hover:text-[var(--ink-primary)] disabled:opacity-40"
          >
            Esc
          </button>
        </div>

        {report ? (
          <div className="space-y-3.5">
            <div className="space-y-2 rounded-[8px] border border-[var(--border)] border-l-2 border-l-[var(--green)] bg-[var(--bg-window)] p-3.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-ui-13 font-semibold text-[var(--ink-primary)]">
                  {report.project.name}
                </span>
                <span className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-btn)] px-2 py-0.5 text-ui-10 text-[var(--green)]">
                  {projectKindLabel(report.analysis.detected_kind)}
                </span>
              </div>
              <p className="kleiber-mono text-ui-11 text-[var(--ink-muted)]">
                {report.project.relative_path}
                {report.analysis.git_branch
                  ? ` · ${report.analysis.git_branch}`
                  : ""}
              </p>
              {report.analysis.summary && (
                <p className="text-ui-12 leading-relaxed text-[var(--ink-secondary)]">
                  {report.analysis.summary}
                </p>
              )}

              <div className="flex flex-wrap gap-1.5 pt-1">
                {report.analysis.stack.length > 0 ? (
                  report.analysis.stack.map((tech) => (
                    <span
                      key={tech}
                      className="kleiber-mono rounded-[4px] border border-[var(--border)] bg-[var(--bg-sidebar)] px-2 py-0.5 text-ui-10h text-[var(--ink-secondary)]"
                    >
                      {tech}
                    </span>
                  ))
                ) : (
                  <span className="text-ui-11 text-[var(--ink-muted)]">
                    No language manifests detected
                  </span>
                )}
              </div>

              <div className="flex flex-wrap gap-2 border-t border-[var(--border-subtle)] pt-2 text-ui-10h text-[var(--ink-muted)]">
                {report.analysis.gate_command && (
                  <span className="kleiber-mono">
                    Gate: {report.analysis.gate_command}
                  </span>
                )}
                <span>
                  {report.memory_bootstrapped
                    ? "MEMORY.md bootstrapped"
                    : report.analysis.has_memory_md
                      ? "Existing MEMORY.md preserved"
                      : "MEMORY.md skipped"}
                </span>
                <span>{describeConventions(report)}</span>
                {report.analysis.has_agents_md && <span>AGENTS.md found</span>}
              </div>
            </div>

            <div className="space-y-1.5">
              <span className="text-ui-10h font-medium uppercase tracking-[0.4px] text-[var(--ink-muted)]">
                Setup &amp; Analysis Steps
              </span>
              <ul className="space-y-1 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3 text-ui-11h">
                {report.steps.map((step, idx) => (
                  <li
                    key={`${step.stage}-${idx}`}
                    className="flex items-start justify-between gap-2"
                  >
                    <span className="text-[var(--ink-secondary)]">
                      <span
                        className={
                          step.status === "completed"
                            ? "mr-1.5 text-[var(--green)]"
                            : "mr-1.5 text-[var(--ink-muted)]"
                        }
                      >
                        {step.status === "completed" ? "✓" : "○"}
                      </span>
                      {step.label}
                    </span>
                    <span className="truncate text-right text-ui-10h text-[var(--ink-muted)]">
                      {step.detail}
                    </span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => {
                  onOpenProject(report.project.id);
                  onClose();
                }}
                className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
              >
                Open Workspace
              </button>
            </div>
          </div>
        ) : (
          <form onSubmit={handleSubmit} className="space-y-3.5">
            <div
              role="group"
              aria-label="Workspace onboarding source"
              className="grid grid-cols-3 gap-1 rounded-[7px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-1"
            >
              {MODE_TABS.map((tab) => (
                <button
                  key={tab.id}
                  type="button"
                  disabled={submitting}
                  onClick={() => handleModeChange(tab.id)}
                  className={`rounded-[5px] px-2.5 py-1.5 text-ui-12 font-medium transition ${
                    mode === tab.id
                      ? "bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
                      : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
                  }`}
                >
                  {tab.label}
                </button>
              ))}
            </div>

            {mode === "git_clone" && (
              <div className="space-y-1">
                <label
                  htmlFor="onboard-repo-url"
                  className="block text-ui-11 font-medium text-[var(--ink-secondary)]"
                >
                  Git Repository URL
                </label>
                <input
                  id="onboard-repo-url"
                  aria-label="Git repository URL"
                  type="text"
                  disabled={submitting}
                  placeholder="https://github.com/owner/repository"
                  value={repositoryUrl}
                  onChange={(e) => handleRepositoryUrlChange(e.target.value)}
                  className="kleiber-mono w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2 text-ui-12 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:border-[var(--border-hover)] focus:outline-none disabled:opacity-60"
                />
              </div>
            )}

            <div className="space-y-1">
              <label
                htmlFor="onboard-name"
                className="block text-ui-11 font-medium text-[var(--ink-secondary)]"
              >
                Workspace Name
              </label>
              <input
                id="onboard-name"
                aria-label="Workspace name"
                type="text"
                disabled={submitting}
                placeholder="Workspace name"
                value={name}
                onChange={(e) => handleNameChange(e.target.value)}
                className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2 text-ui-13 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:border-[var(--border-hover)] focus:outline-none disabled:opacity-60"
              />
            </div>

            <div className="space-y-1">
              <label
                htmlFor="onboard-path"
                className="block text-ui-11 font-medium text-[var(--ink-secondary)]"
              >
                {mode === "local_existing"
                  ? "Local Folder Path"
                  : "Target Local Folder"}
              </label>
              <div className="flex gap-2">
                <input
                  id="onboard-path"
                  aria-label="Target local path"
                  type="text"
                  disabled={submitting}
                  placeholder={`${defaultBaseDir}/my-app`}
                  value={targetPath}
                  onChange={(e) => handleTargetPathChange(e.target.value)}
                  className="kleiber-mono flex-1 rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-3 py-2 text-ui-12 text-[var(--ink-primary)] placeholder-[var(--ink-ghost)] focus:border-[var(--border-hover)] focus:outline-none disabled:opacity-60"
                />
                <button
                  type="button"
                  disabled={submitting || pickingDir}
                  onClick={() => void handleBrowseDirectory()}
                  className="rounded-[6px] border border-[var(--border)] bg-[var(--bg-btn)] px-3 text-ui-12 text-[var(--ink-secondary)] transition hover:border-[var(--border-hover)] hover:text-[var(--ink-primary)] disabled:opacity-50"
                >
                  {pickingDir ? "Opening..." : "Browse..."}
                </button>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2">
              {mode !== "git_clone" && (
                <div className="space-y-1">
                  <label
                    htmlFor="onboard-kind"
                    className="block text-ui-11 font-medium text-[var(--ink-secondary)]"
                  >
                    Workspace Kind
                  </label>
                  {mode === "local_existing" ? (
                    <select
                      id="onboard-kind"
                      aria-label="Workspace kind"
                      disabled={submitting}
                      value={existingKind}
                      onChange={(e) =>
                        setExistingKind(e.target.value as "auto" | ProjectKind)
                      }
                      className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-12 text-[var(--ink-secondary)]"
                    >
                      <option value="auto">Auto-detect (.git)</option>
                      <option value="git_repository">Git Repository</option>
                      <option value="non_code_workspace">
                        Non-Code Workspace
                      </option>
                    </select>
                  ) : (
                    <select
                      id="onboard-kind"
                      aria-label="Workspace kind"
                      disabled={submitting}
                      value={newKind}
                      onChange={(e) => {
                        const nextKind = e.target.value as ProjectKind;
                        setNewKind(nextKind);
                        if (!pathTouched && name.trim()) {
                          const nextBase = inferDefaultWorkspacesDir(
                            projects,
                            nextKind,
                            defaultWorkspacesDir,
                          );
                          setTargetPath(suggestTargetPath(name, nextBase));
                        }
                      }}
                      className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-12 text-[var(--ink-secondary)]"
                    >
                      <option value="git_repository">
                        Git Repository (git init)
                      </option>
                      <option value="non_code_workspace">
                        Non-Code Workspace
                      </option>
                    </select>
                  )}
                </div>
              )}

              <div
                className={
                  mode === "git_clone" ? "col-span-2 space-y-1" : "space-y-1"
                }
              >
                <label
                  htmlFor="onboard-phase"
                  className="block text-ui-11 font-medium text-[var(--ink-secondary)]"
                >
                  Initial Phase
                </label>
                <select
                  id="onboard-phase"
                  aria-label="Initial phase"
                  disabled={submitting}
                  value={phase}
                  onChange={(e) => setPhase(e.target.value as ProjectPhase)}
                  className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-12 text-[var(--ink-secondary)]"
                >
                  {PROJECT_PHASES.map((p) => (
                    <option key={p} value={p}>
                      {phaseLabel(p)}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            {workflowApplies && (
              <div className="space-y-1">
                <label
                  htmlFor="onboard-workflow"
                  className="block text-ui-11 font-medium text-[var(--ink-secondary)]"
                >
                  Git Workflow
                </label>
                <select
                  id="onboard-workflow"
                  aria-label="Git workflow"
                  disabled={submitting}
                  value={workflowChoice}
                  onChange={(e) =>
                    setWorkflowChoice(e.target.value as WorkflowChoice)
                  }
                  className="w-full rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-2 text-ui-12 text-[var(--ink-secondary)]"
                >
                  <option value="auto">
                    Auto: trunk for your own repos, external otherwise
                  </option>
                  <option value="trunk">Trunk: commit and push to main</option>
                  <option value="external">
                    External: branches + pull requests, never push main
                  </option>
                </select>
                <p className="text-ui-10h text-[var(--ink-muted)]">
                  Written to the project&apos;s KLEIBER.md (never overwrites an
                  existing one).
                </p>
              </div>
            )}

            <label className="flex cursor-pointer items-center gap-2 rounded-[6px] border border-[var(--border-subtle)] bg-[var(--bg-window)] px-3 py-2 text-ui-12 text-[var(--ink-secondary)]">
              <input
                type="checkbox"
                aria-label="Bootstrap MEMORY.md"
                disabled={submitting}
                checked={bootstrapMemory}
                onChange={(e) => setBootstrapMemory(e.target.checked)}
                className="accent-[var(--blue)]"
              />
              <span>
                Analyze structure &amp; bootstrap initial{" "}
                <code className="kleiber-mono text-ui-11 text-[var(--ink-primary)]">
                  MEMORY.md
                </code>{" "}
                (never overwrites existing)
              </span>
            </label>

            {submitting && progress && (
              <div
                role="status"
                aria-live="polite"
                className="space-y-2 rounded-[8px] border border-[var(--blue)]/40 bg-[var(--bg-window)] p-3"
              >
                <div className="flex items-center justify-between gap-2 text-ui-12 text-[var(--ink-primary)]">
                  <span className="inline-flex items-center gap-2">
                    <span className="text-[var(--blue)]">
                      <Spinner />
                    </span>
                    {progress.message}
                  </span>
                  <span className="kleiber-mono text-ui-10h text-[var(--ink-muted)]">
                    {progress.step_index}/{progress.total_steps}
                  </span>
                </div>
                <div className="h-[4px] overflow-hidden rounded-full bg-[var(--bg-btn)]">
                  <div
                    className="h-full rounded-full bg-[var(--blue)] transition-all duration-300"
                    style={{ width: `${progressPct}%` }}
                  />
                </div>
              </div>
            )}

            {formError && (
              <div
                role="alert"
                className="rounded-[7px] border border-[var(--amber)]/45 bg-[var(--bg-window)] px-3 py-2 text-ui-12 text-[var(--amber)]"
              >
                {formError}
              </div>
            )}

            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                disabled={submitting}
                onClick={onClose}
                className="h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 text-[var(--ink-secondary)] disabled:opacity-40"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={submitting}
                className="inline-flex h-[30px] items-center gap-1.5 rounded-[5px] bg-[var(--btn-primary-bg)] px-3.5 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-50"
              >
                {submitting && <Spinner />}
                {submitting ? "Setting up..." : submitLabel}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
