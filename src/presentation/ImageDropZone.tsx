import { useEffect, useRef, useState } from "react";
import {
  formatFileSize,
  isPointInRect,
  mergeImageDrafts,
  removeImageDraft,
  type ImageDraft,
  type ImageSourcePreview,
} from "../domain/attachments";
import type { FileDropEvent } from "../domain/terminalDrop";

interface ImageDropZoneProps {
  drafts: ImageDraft[];
  onChange: (drafts: ImageDraft[]) => void;
  onSubscribeFileDrop: (
    handler: (event: FileDropEvent) => void,
  ) => Promise<() => void>;
  onPreviewImages: (paths: string[]) => Promise<ImageSourcePreview[]>;
  onPickImages: () => Promise<string[]>;
}

/**
 * Drop zone for task images. Native drops are window-wide, so the zone
 * hit-tests the drop point against its own box and ignores everything else
 * (including drops meant for the terminal).
 */
export function ImageDropZone({
  drafts,
  onChange,
  onSubscribeFileDrop,
  onPreviewImages,
  onPickImages,
}: ImageDropZoneProps) {
  const zoneRef = useRef<HTMLDivElement | null>(null);
  const draftsRef = useRef(drafts);
  draftsRef.current = drafts;
  const [dragOver, setDragOver] = useState(false);
  const [errors, setErrors] = useState<string[]>([]);

  const addPathsRef = useRef<(paths: string[]) => Promise<void>>(
    async () => {},
  );
  addPathsRef.current = async (paths: string[]) => {
    if (paths.length === 0) return;
    try {
      const checked = await onPreviewImages(paths);
      const merged = mergeImageDrafts(draftsRef.current, checked);
      draftsRef.current = merged.drafts;
      setErrors(merged.rejected);
      onChange(merged.drafts);
    } catch (e) {
      setErrors([e instanceof Error ? e.message : String(e)]);
    }
  };

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    const isOverZone = (x: number, y: number) => {
      const zone = zoneRef.current;
      return zone ? isPointInRect(x, y, zone.getBoundingClientRect()) : false;
    };

    onSubscribeFileDrop((event) => {
      if (disposed) return;
      if (event.type === "over") {
        setDragOver(isOverZone(event.x, event.y));
        return;
      }
      setDragOver(false);
      if (event.type !== "drop" || !isOverZone(event.x, event.y)) return;
      void addPathsRef.current(event.paths);
    })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch(() => {});

    return () => {
      disposed = true;
      unlisten?.();
    };
    // The subscription is bound once; handlers read the latest props via refs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function pickFiles() {
    try {
      await addPathsRef.current(await onPickImages());
    } catch (e) {
      setErrors([e instanceof Error ? e.message : String(e)]);
    }
  }

  function remove(path: string) {
    const next = removeImageDraft(draftsRef.current, path);
    draftsRef.current = next;
    setErrors([]);
    onChange(next);
  }

  return (
    <div className="space-y-2">
      <div
        ref={zoneRef}
        data-testid="image-drop-zone"
        data-drag-over={dragOver}
        className={`flex flex-wrap items-center justify-between gap-2 rounded-[6px] border border-dashed px-3 py-2.5 text-ui-11 ${
          dragOver
            ? "border-[var(--blue)] bg-[var(--bg-active-row)] text-[var(--ink-primary)]"
            : "border-[var(--border)] bg-[var(--bg-window)] text-[var(--ink-muted)]"
        }`}
      >
        <span>
          {dragOver
            ? "Release to attach images"
            : "Drop PNG, JPEG, GIF or WebP images here to attach them"}
        </span>
        <button
          type="button"
          onClick={() => void pickFiles()}
          className="h-[26px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-btn)] px-2.5 text-ui-11 text-[var(--ink-body)] hover:text-[var(--ink-primary)]"
        >
          Choose images…
        </button>
      </div>

      {errors.length > 0 && (
        <ul role="alert" className="space-y-0.5 text-ui-11 text-[var(--red)]">
          {errors.map((message) => (
            <li key={message}>{message}</li>
          ))}
        </ul>
      )}

      {drafts.length > 0 && (
        <ul aria-label="Attached images" className="flex flex-wrap gap-2">
          {drafts.map((draft) => (
            <li
              key={draft.path}
              className="relative w-[84px] overflow-hidden rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)]"
            >
              <img
                src={draft.previewUrl}
                alt={draft.fileName}
                className="h-[64px] w-full object-cover"
              />
              <p
                className="truncate px-1 pt-0.5 text-ui-10 text-[var(--ink-secondary)]"
                title={draft.fileName}
              >
                {draft.fileName}
              </p>
              <p className="px-1 pb-0.5 text-ui-9h text-[var(--ink-muted)]">
                {formatFileSize(draft.sizeBytes)}
              </p>
              <button
                type="button"
                aria-label={`Remove ${draft.fileName}`}
                onClick={() => remove(draft.path)}
                className="absolute right-0.5 top-0.5 flex h-[18px] w-[18px] items-center justify-center rounded-full bg-black/65 text-ui-11 leading-none text-white hover:bg-black/85"
              >
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
