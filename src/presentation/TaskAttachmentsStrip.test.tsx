import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { TaskAttachment } from "../domain/attachments";
import { TaskAttachmentsStrip } from "./TaskAttachmentsStrip";

const A: TaskAttachment = {
  file_name: "a.png",
  mime_type: "image/png",
  size_bytes: 2048,
  stored_path: "t1/01-a.png",
};
const B: TaskAttachment = { ...A, file_name: "b.png", stored_path: "t1/02-b.png" };

describe("TaskAttachmentsStrip", () => {
  it("renders nothing without images", () => {
    const { container } = render(
      <TaskAttachmentsStrip
        taskId="t1"
        attachments={[]}
        onLoadPreview={vi.fn()}
        onRemove={vi.fn()}
      />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("shows a thumbnail per attached image once it loads", async () => {
    const load = vi.fn(async (_t: string, path: string) => `data:image/png;base64,${path}`);
    render(
      <TaskAttachmentsStrip
        taskId="t1"
        attachments={[A, B]}
        onLoadPreview={load}
        onRemove={vi.fn()}
      />,
    );
    expect(screen.getAllByText("Loading…")).toHaveLength(2);
    expect(await screen.findByAltText("a.png")).toHaveAttribute(
      "src",
      "data:image/png;base64,t1/01-a.png",
    );
    expect(await screen.findByAltText("b.png")).toBeInTheDocument();
    expect(screen.getAllByText("2.0 KB")).toHaveLength(2);
    expect(load).toHaveBeenCalledWith("t1", "t1/01-a.png");
  });

  it("says so when a thumbnail cannot be read", async () => {
    render(
      <TaskAttachmentsStrip
        taskId="t1"
        attachments={[A]}
        onLoadPreview={async () => {
          throw new Error("missing");
        }}
        onRemove={vi.fn()}
      />,
    );
    expect(await screen.findByText("Unavailable")).toBeInTheDocument();
  });

  it("removes an image through its button", async () => {
    const remove = vi.fn().mockResolvedValue(undefined);
    render(
      <TaskAttachmentsStrip
        taskId="t1"
        attachments={[A]}
        onLoadPreview={async () => "data:image/png;base64,x"}
        onRemove={remove}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Remove a.png" }));
    expect(remove).toHaveBeenCalledWith("t1", "t1/01-a.png");
  });

  it("disables removal while an action is running", async () => {
    render(
      <TaskAttachmentsStrip
        taskId="t1"
        attachments={[A]}
        disabled
        onLoadPreview={async () => "data:image/png;base64,x"}
        onRemove={vi.fn()}
      />,
    );
    await waitFor(() => expect(screen.getByAltText("a.png")).toBeInTheDocument());
    expect(screen.getByRole("button", { name: "Remove a.png" })).toBeDisabled();
  });
});
