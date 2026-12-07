import { describe, expect, it, vi } from "vitest";
import { TauriSystemAdapter } from "./tauriAdapter";
import type { HealthSummary, ModelRecommendation } from "../domain/health";

describe("TauriSystemAdapter", () => {
  it("invokes get_health and recommend_routing over IPC", async () => {
    const health: HealthSummary = {
      app_name: "Kleiber",
      version: "0.1.0",
      configured_providers: [],
      open_source_mode: true,
    };
    const recommendation: ModelRecommendation = {
      provider_id: "antigravity",
      provider_name: "Antigravity (Google AI Pro)",
      provider_kind: "agy_cli",
      model: "gemini-4-hydrogen-low",
      effort: "low",
      reason: "Light task",
    };
    const call = vi
      .fn()
      .mockResolvedValueOnce(health)
      .mockResolvedValueOnce(recommendation);
    const adapter = new TauriSystemAdapter(call);

    expect(await adapter.getHealth()).toEqual(health);
    expect(await adapter.recommendRouting("light")).toEqual(recommendation);
  });

  it("invokes all portfolio, Kanban, and memory IPC commands", async () => {
    const call = vi.fn().mockResolvedValue({});
    const adapter = new TauriSystemAdapter(call);

    await adapter.listProjects();
    await adapter.registerProject({
      id: "p1",
      name: "Demo",
      relative_path: "~/Projects/demo",
      kind: "git_repository",
      phase: "prioritized",
    });
    await adapter.changeProjectPhase("p1", "queue");
    await adapter.listTasks({
      project_id: null,
      status: null,
      priority: null,
      prioritized_only: false,
    });
    await adapter.createTask({
      id: "t1",
      project_id: "p1",
      external_code: null,
      title: "Test",
      description: "",
      status: "todo",
      priority: "high",
      complexity: "light",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
    });
    await adapter.moveTask("t1", "in_progress");
    await adapter.blockTask("t1", "Decision");
    await adapter.unblockTask("t1");
    await adapter.importTasks("p1", "~/f.json", "features_json");
    await adapter.readMemory("p1");
    await adapter.saveMemory("p1", "# MEMORY");
    await adapter.exportKanban("p1");

    expect(call.mock.calls.map((c) => c[0])).toEqual([
      "cmd_list_projects",
      "cmd_register_project",
      "cmd_change_project_phase",
      "cmd_list_tasks",
      "cmd_create_task",
      "cmd_move_task",
      "cmd_block_task",
      "cmd_unblock_task",
      "cmd_import_tasks",
      "cmd_read_memory",
      "cmd_save_memory",
      "cmd_export_kanban",
    ]);
  });
});
