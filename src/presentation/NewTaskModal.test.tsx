import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ImageSourcePreview } from "../domain/attachments";
import type { NewTaskInput, Project } from "../domain/portfolio";
import type { FileDropEvent } from "../domain/terminalDrop";
import type {
  TriageSessionRequest,
  TriageSessionResponse,
} from "../domain/triage";
import { NewTaskModal } from "./WorkspaceModals";

const project: Project = {
  id: "p1",
  name: "Demo",
  relative_path: "~/demo",
  kind: "git_repository",
  phase: "prioritized",
};

function checked(path: string): ImageSourcePreview {
  return {
    path,
    file_name: path.split("/").pop()!,
    size_bytes: 10,
    data_url: `data:image/png;base64,${path}`,
    error: null,
  };
}

type CreateFn = (
  input: NewTaskInput,
  paths: string[],
) => Promise<string | null>;

type TriageFn = (
  request: TriageSessionRequest,
) => Promise<TriageSessionResponse | null>;

async function setup(
  onCreate = vi.fn<CreateFn>().mockResolvedValue(null),
  onTriageTurn: ReturnType<typeof vi.fn<TriageFn>> = vi.fn<TriageFn>(),
  mode: "Manual" | "Ask Agent" = "Manual",
) {
  let emit: (event: FileDropEvent) => void = () => {};
  const onClose = vi.fn();
  render(
    <NewTaskModal
      projects={[project]}
      providers={[]}
      defaultProjectId="p1"
      onCreate={onCreate}
      onSubscribeFileDrop={async (handler) => {
        emit = handler;
        return () => {};
      }}
      onPreviewImages={async (paths) => paths.map(checked)}
      onPickImages={async () => []}
      onTriageTurn={onTriageTurn}
      onStartScopedTask={vi.fn()}
      onClose={onClose}
    />,
  );
  if (mode === "Manual") {
    await userEvent.click(screen.getByRole("button", { name: "Manual" }));
  }
  const zone = screen.getByTestId("image-drop-zone");
  zone.getBoundingClientRect = () =>
    ({ left: 0, top: 0, right: 400, bottom: 80, width: 400, height: 80 }) as DOMRect;
  return { zone, onCreate, onTriageTurn, onClose, emit: (e: FileDropEvent) => act(() => emit(e)) };
}

describe("NewTaskModal image attachments", () => {
  it("previews dropped images and saves the task with their paths", async () => {
    const t = await setup();
    t.emit({ type: "drop", paths: ["/drop/a.png", "/drop/b.png"], x: 10, y: 10 });
    expect(await screen.findByAltText("a.png")).toBeInTheDocument();
    expect(screen.getByAltText("b.png")).toBeInTheDocument();

    await userEvent.type(screen.getByPlaceholderText("Task title..."), "Fix layout");
    await userEvent.click(screen.getByRole("button", { name: "Create task" }));

    await waitFor(() => expect(t.onCreate).toHaveBeenCalledTimes(1));
    const [input, paths] = t.onCreate.mock.calls[0]!;
    expect(input.title).toBe("Fix layout");
    expect(paths).toEqual(["/drop/a.png", "/drop/b.png"]);
    expect(t.onClose).toHaveBeenCalled();
  });

  it("does not send an image removed before saving", async () => {
    const t = await setup();
    t.emit({ type: "drop", paths: ["/drop/a.png", "/drop/b.png"], x: 10, y: 10 });
    await screen.findByAltText("a.png");
    await userEvent.click(screen.getByRole("button", { name: "Remove a.png" }));

    await userEvent.type(screen.getByPlaceholderText("Task title..."), "Fix layout");
    await userEvent.click(screen.getByRole("button", { name: "Create task" }));
    await waitFor(() => expect(t.onCreate).toHaveBeenCalled());
    expect(t.onCreate.mock.calls[0]![1]).toEqual(["/drop/b.png"]);
  });

  it("creates a task without images", async () => {
    const t = await setup();
    await userEvent.type(screen.getByPlaceholderText("Task title..."), "Plain");
    await userEvent.click(screen.getByRole("button", { name: "Create task" }));
    await waitFor(() => expect(t.onCreate).toHaveBeenCalled());
    expect(t.onCreate.mock.calls[0]![1]).toEqual([]);
  });

  it("stays open and shows why when the task cannot be created", async () => {
    const t = await setup(
      vi.fn<CreateFn>().mockResolvedValue("'huge.png' is 20000000 bytes; too large"),
    );
    t.emit({ type: "drop", paths: ["/drop/a.png"], x: 10, y: 10 });
    await screen.findByAltText("a.png");
    await userEvent.type(screen.getByPlaceholderText("Task title..."), "Fix layout");
    await userEvent.click(screen.getByRole("button", { name: "Create task" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("too large");
    expect(t.onClose).not.toHaveBeenCalled();
    expect(screen.getByAltText("a.png")).toBeInTheDocument();
  });
});

function scoped(overrides: Partial<TriageSessionResponse> = {}): TriageSessionResponse {
  return {
    task: {
      id: "task-1",
      project_id: "p1",
      external_code: null,
      title: "Fix login",
      description: "d",
      status: "todo",
      priority: "high",
      complexity: "standard",
      verification_command: null,
      depends_on: [],
      blocked_by: null,
      attachments: [
        { file_name: "a.png", mime_type: "image/png", size_bytes: 10, stored_path: "task-1/01-a.png" },
      ],
    },
    created: true,
    provider_name: "Claude Code (Pro)",
    model: "haiku",
    assistant_reply: "Done.",
    follow_up_questions: [],
    history: [],
    attachment_error: null,
    ...overrides,
  };
}

describe("NewTaskModal image attachments in Ask Agent mode", () => {
  it("sends dropped images with the prompt and clears them once attached", async () => {
    const triage = vi.fn<TriageFn>().mockResolvedValue(scoped());
    const t = await setup(undefined, triage, "Ask Agent");
    t.emit({ type: "drop", paths: ["/drop/a.png"], x: 10, y: 10 });
    expect(await screen.findByAltText("a.png")).toBeInTheDocument();

    await userEvent.type(screen.getByLabelText("Semantic task prompt"), "Fix the login bug");
    await userEvent.click(screen.getByRole("button", { name: "Scope with Agent" }));

    await waitFor(() => expect(triage).toHaveBeenCalledTimes(1));
    expect(triage.mock.calls[0]![0].attachment_paths).toEqual(["/drop/a.png"]);
    expect(await screen.findByText(/1 image attached to the task/)).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByAltText("a.png")).toBeNull());
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("keeps the images and says so when the task was saved without them", async () => {
    const triage = vi
      .fn<TriageFn>()
      .mockResolvedValue(scoped({ attachment_error: "disk full" }));
    const t = await setup(undefined, triage, "Ask Agent");
    t.emit({ type: "drop", paths: ["/drop/a.png"], x: 10, y: 10 });
    await screen.findByAltText("a.png");
    await userEvent.type(screen.getByLabelText("Semantic task prompt"), "Fix it");
    await userEvent.click(screen.getByRole("button", { name: "Scope with Agent" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("images were not attached: disk full");
    expect(screen.getByAltText("a.png")).toBeInTheDocument();
  });

  it("omits the image count when the task has none", async () => {
    const response = scoped();
    response.task.attachments = [];
    const triage = vi.fn<TriageFn>().mockResolvedValue(response);
    await setup(undefined, triage, "Ask Agent");
    await userEvent.type(screen.getByLabelText("Semantic task prompt"), "Plain");
    await userEvent.click(screen.getByRole("button", { name: "Scope with Agent" }));
    await screen.findByText("Task created on board · To Do");
    expect(screen.queryByText(/attached to the task/)).toBeNull();
    expect(triage.mock.calls[0]![0].attachment_paths).toEqual([]);
  });
});
