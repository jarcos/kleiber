import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ConventionsSection } from "./ConventionsSection";
import type { ConventionsRefreshReport } from "../domain/conventions";

const reports: ConventionsRefreshReport[] = [
  { project_id: "a", project_name: "Alpha", status: "outdated", detail: "Version 1 → 2" },
  { project_id: "b", project_name: "Beta", status: "outdated", detail: "Version 1 → 2" },
  { project_id: "c", project_name: "Gamma", status: "unchanged", detail: "Up to date (version 2)" },
  { project_id: "d", project_name: "Delta", status: "skipped", detail: "Missing profile markers" },
];

function setup() {
  const preview = vi.fn().mockResolvedValue(reports);
  const refresh = vi.fn().mockImplementation(async (ids: string[]) =>
    reports.filter((report) => ids.includes(report.project_id)).map((report) => ({ ...report, status: "refreshed" })),
  );
  render(<ConventionsSection onPreview={preview} onRefresh={refresh} />);
  return { preview, refresh, user: userEvent.setup() };
}

describe("Conventions refresh", () => {
  it("previews all projects before allowing an explicit per-project or bulk refresh", async () => {
    const { user, preview, refresh } = setup();
    expect(preview).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: /Refresh all/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Preview refresh" }));
    expect(await screen.findByText("Missing profile markers")).toBeVisible();
    expect(screen.getByText("Up to date (version 2)")).toBeVisible();
    expect(refresh).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Refresh Gamma" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Refresh Alpha" }));
    expect(refresh).toHaveBeenCalledWith(["a"]);
    expect(await screen.findByText("Refreshed")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Refresh all (1)" }));
    expect(refresh).toHaveBeenLastCalledWith(["b"]);
    expect(await screen.findAllByText("Refreshed")).toHaveLength(2);
    expect(screen.queryByRole("button", { name: /Refresh all/ })).not.toBeInTheDocument();
  });

  it("reports failed preview and refresh requests and allows retry", async () => {
    const { user, preview, refresh } = setup();
    preview.mockRejectedValueOnce("Cannot list projects");
    await user.click(screen.getByRole("button", { name: "Preview refresh" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Cannot list projects");
    await user.click(screen.getByRole("button", { name: "Preview refresh" }));
    await screen.findByText("Alpha");
    refresh.mockRejectedValueOnce("Cannot write files");
    await user.click(screen.getByRole("button", { name: "Refresh all (2)" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Cannot write files");
    expect(screen.getByRole("button", { name: "Refresh all (2)" })).toBeEnabled();
  });

  it("reports an empty portfolio", async () => {
    const { user, preview } = setup();
    preview.mockResolvedValueOnce([]);
    await user.click(screen.getByRole("button", { name: "Preview refresh" }));
    expect(await screen.findByText("No registered projects.")).toBeVisible();
  });
});
