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

/** Narrow application port bridging the UI to Kleiber's Rust core. */
export interface SystemPort {
  getHealth(): Promise<HealthSummary>;
  recommendRouting(
    complexity: TaskComplexity,
    providers?: ProviderProfile[],
  ): Promise<ModelRecommendation>;
  listProjects(): Promise<Project[]>;
  registerProject(command: RegisterProjectCommand): Promise<Project>;
  changeProjectPhase(
    projectId: string,
    nextPhase: ProjectPhase,
  ): Promise<Project>;
  listTasks(filter: KanbanFilter): Promise<Task[]>;
  createTask(input: NewTaskInput): Promise<Task>;
  moveTask(taskId: string, nextStatus: KanbanStatus): Promise<Task>;
  blockTask(taskId: string, reason: string): Promise<Task>;
  unblockTask(taskId: string): Promise<Task>;
  importTasks(
    projectId: string,
    filePath: string,
    format: ImportFormat,
  ): Promise<ImportSummary>;
  readMemory(projectId: string): Promise<MemoryDocument>;
  saveMemory(projectId: string, content: string): Promise<MemoryDocument>;
  exportKanban(projectId: string): Promise<string>;
}
