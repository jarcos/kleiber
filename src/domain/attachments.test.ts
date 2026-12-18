import { describe, expect, it } from "vitest";
import {
  MAX_ATTACHMENTS_PER_TASK,
  formatFileSize,
  isPointInRect,
  mergeImageDrafts,
  removeImageDraft,
  type ImageDraft,
  type ImageSourcePreview,
} from "./attachments";

function file(name: string, size = 10, error: string | null = null) {
  const preview: ImageSourcePreview = {
    path: `/drop/${name}`,
    file_name: name,
    size_bytes: size,
    data_url: error ? null : `data:image/png;base64,${name}`,
    error,
  };
  return preview;
}

describe("mergeImageDrafts", () => {
  it("adds valid files in order with their previews", () => {
    const { drafts, rejected } = mergeImageDrafts(
      [],
      [file("a.png"), file("b.png")],
    );
    expect(rejected).toEqual([]);
    expect(drafts.map((d) => d.fileName)).toEqual(["a.png", "b.png"]);
    expect(drafts[0]).toEqual({
      path: "/drop/a.png",
      fileName: "a.png",
      sizeBytes: 10,
      previewUrl: "data:image/png;base64,a.png",
    });
  });

  it("keeps the backend's message for refused files and adds the rest", () => {
    const { drafts, rejected } = mergeImageDrafts(
      [],
      [
        file("a.png"),
        file("notes.pdf", 5, "'notes.pdf' is not a supported image"),
      ],
    );
    expect(drafts).toHaveLength(1);
    expect(rejected).toEqual(["'notes.pdf' is not a supported image"]);
  });

  it("reports a file with neither preview nor message", () => {
    const odd: ImageSourcePreview = { ...file("a.png"), data_url: null };
    expect(mergeImageDrafts([], [odd]).rejected).toEqual([
      "'a.png' cannot be previewed",
    ]);
  });

  it("refuses duplicates by name (ignoring case) and size, within and across drops", () => {
    const first = mergeImageDrafts([], [file("a.png"), file("A.PNG")]);
    expect(first.drafts).toHaveLength(1);
    expect(first.rejected).toEqual(["'A.PNG' is already attached"]);
    const second = mergeImageDrafts(first.drafts, [
      file("a.png"),
      file("a.png", 11),
    ]);
    expect(second.drafts).toHaveLength(2);
    expect(second.rejected).toEqual(["'a.png' is already attached"]);
  });

  it("stops at the count cap", () => {
    const many = Array.from({ length: MAX_ATTACHMENTS_PER_TASK + 2 }, (_, i) =>
      file(`i${i}.png`, i + 1),
    );
    const { drafts, rejected } = mergeImageDrafts([], many);
    expect(drafts).toHaveLength(MAX_ATTACHMENTS_PER_TASK);
    expect(rejected).toHaveLength(2);
    expect(rejected[0]).toContain(`at most ${MAX_ATTACHMENTS_PER_TASK}`);
  });
});

describe("draft helpers", () => {
  it("removes a draft by path", () => {
    const drafts: ImageDraft[] = mergeImageDrafts(
      [],
      [file("a.png"), file("b.png")],
    ).drafts;
    expect(
      removeImageDraft(drafts, "/drop/a.png").map((d) => d.fileName),
    ).toEqual(["b.png"]);
    expect(removeImageDraft(drafts, "/nope")).toHaveLength(2);
  });

  it("formats sizes", () => {
    expect(formatFileSize(512)).toBe("512 B");
    expect(formatFileSize(2048)).toBe("2.0 KB");
    expect(formatFileSize(5 * 1024 * 1024)).toBe("5.0 MB");
  });

  it("hit-tests a point against a rectangle, edges included", () => {
    const rect = { left: 10, top: 20, right: 110, bottom: 70 };
    expect(isPointInRect(10, 20, rect)).toBe(true);
    expect(isPointInRect(110, 70, rect)).toBe(true);
    expect(isPointInRect(9, 30, rect)).toBe(false);
    expect(isPointInRect(50, 71, rect)).toBe(false);
  });
});
