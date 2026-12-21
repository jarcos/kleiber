import { useState } from "react";
import type { ConventionsRefreshReport } from "../domain/conventions";

interface Props {
  onPreview: () => Promise<ConventionsRefreshReport[]>;
  onRefresh: (projectIds: string[]) => Promise<ConventionsRefreshReport[]>;
}

const statusLabels: Record<ConventionsRefreshReport["status"], string> = {
  outdated: "Outdated",
  unchanged: "Unchanged",
  skipped: "Skipped",
  refreshed: "Refreshed",
  error: "Failed",
};

const buttonClass = "rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 py-1 text-ui-11 text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-50";

export function ConventionsSection({ onPreview, onRefresh }: Props) {
  const [reports, setReports] = useState<ConventionsRefreshReport[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const outdated = (reports ?? []).filter((report) => report.status === "outdated");

  async function preview() {
    setBusy(true);
    setError(null);
    setReports(null);
    try {
      setReports(await onPreview());
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function refresh(ids: string[]) {
    setBusy(true);
    setError(null);
    try {
      const results = await onRefresh(ids);
      setReports((previous) => previous?.map((report) =>
        results.find((result) => result.project_id === report.project_id) ?? report,
      ) ?? null);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="space-y-3 text-ui-12 text-[var(--ink-primary)]" aria-busy={busy}>
      <h3 className="font-medium">Project conventions (KLEIBER.md)</h3>
      <p className="text-[var(--ink-muted)]">
        Preview which registered projects have older conventions. Refresh replaces the text outside the project profile with the embedded template. Your profile is preserved verbatim.
      </p>
      <div className="flex flex-wrap gap-2">
        <button type="button" className={buttonClass} disabled={busy} onClick={() => void preview()}>
          Preview refresh
        </button>
        {outdated.length > 0 && (
          <button type="button" disabled={busy} onClick={() => void refresh(outdated.map((report) => report.project_id))}
            className="rounded-[5px] bg-[var(--btn-primary-bg)] px-2.5 py-1 text-ui-11 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-50">
            Refresh all ({outdated.length})
          </button>
        )}
      </div>
      {busy && <p role="status" className="text-[var(--ink-muted)]">Checking conventions…</p>}
      {error && <p role="alert" className="text-[var(--amber)]">{error}</p>}
      {reports?.length === 0 && <p className="text-[var(--ink-muted)]">No registered projects.</p>}
      {reports && reports.length > 0 && (
        <ul className="space-y-2" aria-live="polite">
          {reports.map((report) => (
            <li key={report.project_id} className="flex items-center justify-between gap-2 rounded-[8px] border border-[var(--border)] bg-[var(--bg-window)] p-3">
              <div className="min-w-0 break-words">
                <p className="font-medium">{report.project_name}</p>
                <p className="text-ui-11 text-[var(--ink-secondary)]">{statusLabels[report.status]}</p>
                <p className="text-ui-11 text-[var(--ink-muted)]">{report.detail}</p>
              </div>
              {report.status === "outdated" && (
                <button type="button" className={`${buttonClass} shrink-0`} disabled={busy} aria-label={`Refresh ${report.project_name}`} onClick={() => void refresh([report.project_id])}>
                  Refresh
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
