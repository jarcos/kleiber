/** Mirrors the Rust `AttachmentPolicy`; the backend stays the authority. */
export const MAX_ATTACHMENTS_PER_TASK = 8;
export const MAX_ATTACHMENT_BYTES = 10 * 1024 * 1024;
export const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "gif", "webp"] as const;

export interface TaskAttachment {
  file_name: string;
  mime_type: string;
  size_bytes: number;
  stored_path: string;
}

/** A file's check result from the backend, before the task is saved. */
export interface ImageSourcePreview {
  path: string;
  file_name: string;
  size_bytes: number;
  data_url: string | null;
  error: string | null;
}

/** An image the operator chose for a task that does not exist yet. */
export interface ImageDraft {
  path: string;
  fileName: string;
  sizeBytes: number;
  previewUrl: string;
}

export interface DraftMerge {
  drafts: ImageDraft[];
  /** One message per file that was not added. */
  rejected: string[];
}

function sameImage(a: ImageDraft, b: ImageDraft): boolean {
  return (
    a.sizeBytes === b.sizeBytes &&
    a.fileName.toLowerCase() === b.fileName.toLowerCase()
  );
}

/**
 * Adds checked files to the current drafts, in order, refusing duplicates and
 * anything past the count cap. Files the backend refused keep its message.
 */
export function mergeImageDrafts(
  current: ImageDraft[],
  incoming: ImageSourcePreview[],
): DraftMerge {
  const drafts = [...current];
  const rejected: string[] = [];
  for (const file of incoming) {
    if (file.error !== null || file.data_url === null) {
      rejected.push(file.error ?? `'${file.file_name}' cannot be previewed`);
      continue;
    }
    const draft: ImageDraft = {
      path: file.path,
      fileName: file.file_name,
      sizeBytes: file.size_bytes,
      previewUrl: file.data_url,
    };
    if (drafts.some((d) => sameImage(d, draft))) {
      rejected.push(`'${file.file_name}' is already attached`);
      continue;
    }
    if (drafts.length >= MAX_ATTACHMENTS_PER_TASK) {
      rejected.push(
        `'${file.file_name}' was not added: a task can have at most ${MAX_ATTACHMENTS_PER_TASK} images`,
      );
      continue;
    }
    drafts.push(draft);
  }
  return { drafts, rejected };
}

export function removeImageDraft(
  drafts: ImageDraft[],
  path: string,
): ImageDraft[] {
  return drafts.filter((d) => d.path !== path);
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** True when `(x, y)` falls inside the element's box, in CSS pixels. */
export function isPointInRect(
  x: number,
  y: number,
  rect: { left: number; top: number; right: number; bottom: number },
): boolean {
  return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
}
