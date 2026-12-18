import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import type { ImageDraft, ImageSourcePreview } from "../domain/attachments";
import type { FileDropEvent } from "../domain/terminalDrop";
import { ImageDropZone } from "./ImageDropZone";

const ZONE = { left: 100, top: 100, right: 300, bottom: 200 };

function checked(name: string, size = 10, error: string | null = null) {
  return {
    path: `/drop/${name}`,
    file_name: name,
    size_bytes: size,
    data_url: error ? null : `data:image/png;base64,${name}`,
    error,
  } satisfies ImageSourcePreview;
}

function setup(
  options: {
    preview?: (paths: string[]) => Promise<ImageSourcePreview[]>;
    pick?: () => Promise<string[]>;
  } = {},
) {
  let emit: (event: FileDropEvent) => void = () => {};
  const stop = vi.fn();
  const subscribe = vi.fn(async (handler: (event: FileDropEvent) => void) => {
    emit = handler;
    return stop;
  });
  const preview = vi.fn(
    options.preview ??
      (async (paths: string[]) =>
        paths.map((p) => checked(p.split("/").pop()!))),
  );
  const pick = vi.fn(options.pick ?? (async () => []));
  const seen: ImageDraft[][] = [];

  function Harness() {
    const [drafts, setDrafts] = useState<ImageDraft[]>([]);
    return (
      <ImageDropZone
        drafts={drafts}
        onChange={(next) => {
          seen.push(next);
          setDrafts(next);
        }}
        onSubscribeFileDrop={subscribe}
        onPreviewImages={preview}
        onPickImages={pick}
      />
    );
  }

  const view = render(<Harness />);
  const zone = screen.getByTestId("image-drop-zone");
  zone.getBoundingClientRect = () =>
    ({ ...ZONE, width: 200, height: 100, x: 100, y: 100 }) as DOMRect;
  return {
    ...view,
    zone,
    preview,
    pick,
    seen,
    stop,
    emit: (event: FileDropEvent) => act(() => emit(event)),
  };
}

describe("ImageDropZone", () => {
  it("shows previews for images dropped inside the zone", async () => {
    const t = setup();
    await waitFor(() => expect(t.emit).toBeDefined());
    t.emit({
      type: "drop",
      paths: ["/drop/a.png", "/drop/b.png"],
      x: 150,
      y: 150,
    });

    expect(await screen.findByAltText("a.png")).toHaveAttribute(
      "src",
      "data:image/png;base64,a.png",
    );
    expect(screen.getByAltText("b.png")).toBeInTheDocument();
    expect(t.preview).toHaveBeenCalledWith(["/drop/a.png", "/drop/b.png"]);
  });

  it("highlights while dragging over the zone and clears on leave", async () => {
    const t = setup();
    await waitFor(() => expect(t.zone).toBeInTheDocument());
    t.emit({ type: "over", x: 150, y: 150 });
    expect(t.zone).toHaveAttribute("data-drag-over", "true");
    expect(screen.getByText("Release to attach images")).toBeInTheDocument();
    t.emit({ type: "over", x: 500, y: 500 });
    expect(t.zone).toHaveAttribute("data-drag-over", "false");
    t.emit({ type: "over", x: 150, y: 150 });
    t.emit({ type: "leave" });
    expect(t.zone).toHaveAttribute("data-drag-over", "false");
  });

  it("ignores drops outside the zone and drops without files", async () => {
    const t = setup();
    await waitFor(() => expect(t.zone).toBeInTheDocument());
    t.emit({ type: "drop", paths: ["/drop/a.png"], x: 50, y: 50 });
    t.emit({ type: "drop", paths: [], x: 150, y: 150 });
    await act(async () => {});
    expect(t.preview).not.toHaveBeenCalled();
    expect(screen.queryByRole("list", { name: "Attached images" })).toBeNull();
  });

  it("shows why a file was rejected and still attaches the valid ones", async () => {
    const t = setup({
      preview: async () => [
        checked("a.png"),
        checked("notes.pdf", 4, "'notes.pdf' is not a supported image"),
      ],
    });
    await waitFor(() => expect(t.zone).toBeInTheDocument());
    t.emit({
      type: "drop",
      paths: ["/drop/a.png", "/drop/notes.pdf"],
      x: 150,
      y: 150,
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "'notes.pdf' is not a supported image",
    );
    expect(screen.getByAltText("a.png")).toBeInTheDocument();
  });

  it("rejects duplicates and images over the count cap", async () => {
    const many = Array.from({ length: 9 }, (_, i) =>
      checked(`i${i}.png`, i + 1),
    );
    const t = setup({ preview: async () => many });
    await waitFor(() => expect(t.zone).toBeInTheDocument());
    t.emit({ type: "drop", paths: many.map((m) => m.path), x: 150, y: 150 });
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "at most 8 images",
    );
    expect(screen.getAllByRole("img")).toHaveLength(8);
  });

  it("removes a preview before saving", async () => {
    const t = setup();
    await waitFor(() => expect(t.zone).toBeInTheDocument());
    t.emit({
      type: "drop",
      paths: ["/drop/a.png", "/drop/b.png"],
      x: 150,
      y: 150,
    });
    await screen.findByAltText("a.png");

    await userEvent.click(screen.getByRole("button", { name: "Remove a.png" }));
    expect(screen.queryByAltText("a.png")).toBeNull();
    expect(screen.getByAltText("b.png")).toBeInTheDocument();
    expect(t.seen.at(-1)?.map((d) => d.fileName)).toEqual(["b.png"]);
  });

  it("picks images with the file chooser as a fallback", async () => {
    const t = setup({ pick: async () => ["/pick/c.png"] });
    await userEvent.click(
      screen.getByRole("button", { name: /choose images/i }),
    );
    expect(await screen.findByAltText("c.png")).toBeInTheDocument();
    expect(t.pick).toHaveBeenCalled();
  });

  it("does nothing when the chooser is cancelled and reports chooser failures", async () => {
    const cancelled = setup();
    await userEvent.click(
      screen.getByRole("button", { name: /choose images/i }),
    );
    expect(cancelled.preview).not.toHaveBeenCalled();
    cancelled.unmount();

    setup({
      pick: async () => {
        throw new Error("picker unavailable");
      },
    });
    await userEvent.click(
      screen.getByRole("button", { name: /choose images/i }),
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "picker unavailable",
    );
  });

  it("reports a failing preview call", async () => {
    const t = setup({
      preview: async () => {
        throw new Error("ipc down");
      },
    });
    await waitFor(() => expect(t.zone).toBeInTheDocument());
    t.emit({ type: "drop", paths: ["/drop/a.png"], x: 150, y: 150 });
    expect(await screen.findByRole("alert")).toHaveTextContent("ipc down");
  });

  it("stops listening when it unmounts", async () => {
    const t = setup();
    await waitFor(() => expect(t.zone).toBeInTheDocument());
    t.unmount();
    expect(t.stop).toHaveBeenCalled();
  });
});
