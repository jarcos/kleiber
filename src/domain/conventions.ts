export interface ConventionsRefreshReport {
  project_id: string;
  project_name: string;
  status: "outdated" | "unchanged" | "skipped" | "refreshed" | "error";
  detail: string;
}
