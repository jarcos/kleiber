import { invoke } from "@tauri-apps/api/core";
import type { SystemPort } from "../application/systemPort";
import type {
  HealthSummary,
  ModelRecommendation,
  ProviderProfile,
  TaskComplexity,
} from "../domain/health";
import type {
  ImportFormat,
  ImportSummary,
  KanbanFilter,
  KanbanStatus,
  MemoryDocument,
  NewTaskInput,
  Project,
  ProjectPhase,
  RegisterProjectCommand,
  Task,
} from "../domain/portfolio";

export type IpcInvoker = <T>(
  command: string,
  args?: Record<string, unknown>,
) => Promise<T>;

export class TauriSystemAdapter implements SystemPort {
  private readonly call: IpcInvoker;

  constructor(call: IpcInvoker = invoke) {
    this.call = call;
  }

  getHealth(): Promise<HealthSummary> {
    return this.call<HealthSummary>("get_health");
  }

  recommendRouting(
    complexity: TaskComplexity,
    providers?: ProviderProfile[],
  ): Promise<ModelRecommendation> {
    return this.call<ModelRecommendation>("recommend_routing", {
      complexity,
      providers: providers ?? null,
    });
  }

  listProjects(): Promise<Project[]> {
    return this.call<Project[]>("cmd_list_projects");
  }

  registerProject(command: RegisterProjectCommand): Promise<Project> {
    return this.call<Project>("cmd_register_project", { command });
  }

  changeProjectPhase(
    projectId: string,
    nextPhase: ProjectPhase,
  ): Promise<Project> {
    return this.call<Project>("cmd_change_project_phase", {
      projectId,
      nextPhase,
    });
  }

  listTasks(filter: KanbanFilter): Promise<Task[]> {
    return this.call<Task[]>("cmd_list_tasks", { filter });
  }

  createTask(input: NewTaskInput): Promise<Task> {
    return this.call<Task>("cmd_create_task", { input });
  }

  moveTask(taskId: string, nextStatus: KanbanStatus): Promise<Task> {
    return this.call<Task>("cmd_move_task", { taskId, nextStatus });
  }

  blockTask(taskId: string, reason: string): Promise<Task> {
    return this.call<Task>("cmd_block_task", { taskId, reason });
  }

  unblockTask(taskId: string): Promise<Task> {
    return this.call<Task>("cmd_unblock_task", { taskId });
  }

  importTasks(
    projectId: string,
    filePath: string,
    format: ImportFormat,
  ): Promise<ImportSummary> {
    return this.call<ImportSummary>("cmd_import_tasks", {
      projectId,
      filePath,
      format,
    });
  }

  readMemory(projectId: string): Promise<MemoryDocument> {
    return this.call<MemoryDocument>("cmd_read_memory", { projectId });
  }

  saveMemory(projectId: string, content: string): Promise<MemoryDocument> {
    return this.call<MemoryDocument>("cmd_save_memory", { projectId, content });
  }

  exportKanban(projectId: string): Promise<string> {
    return this.call<string>("cmd_export_kanban", { projectId });
  }
}
