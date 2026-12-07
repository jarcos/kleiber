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
}

export interface TriageSessionResponse {
  task: Task;
  created: boolean;
  provider_name: string;
  model: string;
  assistant_reply: string;
  follow_up_questions: string[];
  history: TriageTurn[];
}
