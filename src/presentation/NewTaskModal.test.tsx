import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ImageSourcePreview } from "../domain/attachments";
import type { NewTaskInput, Project } from "../domain/portfolio";
import type { FileDropEvent } from "../domain/terminalDrop";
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

async function setup(
  onCreate = vi.fn<CreateFn>().mockResolvedValue(null),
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
      onTriageTurn={vi.fn()}
      onStartScopedTask={vi.fn()}
      onClose={onClose}
    />,
  );
  await userEvent.click(screen.getByRole("button", { name: "Manual" }));
  const zone = screen.getByTestId("image-drop-zone");
  zone.getBoundingClientRect = () =>
    ({ left: 0, top: 0, right: 400, bottom: 80, width: 400, height: 80 }) as DOMRect;
  return { zone, onCreate, onClose, emit: (e: FileDropEvent) => act(() => emit(e)) };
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
