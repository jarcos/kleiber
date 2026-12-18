import type { Task } from "./portfolio";

export interface TriageTurn {
  role: "user" | "assistant" | string;
  content: string;
}

export interface TriageSessionRequest {
  project_id: string;
  existing_task_id: string | null;
  user_prompt: string;
  history: TriageTurn[];
  provider_override: string | null;
  /** Local image files to attach to the task this turn creates or refines. */
  attachment_paths?: string[];
}

export interface TriageSessionResponse {
  task: Task;
  created: boolean;
  provider_name: string;
  model: string;
  assistant_reply: string;
  follow_up_questions: string[];
  history: TriageTurn[];
  /** Set when the task was saved but its images could not be attached. */
  attachment_error?: string | null;
}
