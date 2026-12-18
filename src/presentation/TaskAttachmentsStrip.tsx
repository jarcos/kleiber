import { useEffect, useState } from "react";
import { formatFileSize, type TaskAttachment } from "../domain/attachments";

interface TaskAttachmentsStripProps {
  taskId: string;
  attachments: TaskAttachment[];
  disabled?: boolean;
  onLoadPreview: (taskId: string, storedPath: string) => Promise<string>;
  onRemove: (taskId: string, storedPath: string) => Promise<void>;
}

function Thumbnail({
  taskId,
  attachment,
  disabled,
  onLoadPreview,
  onRemove,
}: {
  taskId: string;
  attachment: TaskAttachment;
  disabled: boolean;
  onLoadPreview: TaskAttachmentsStripProps["onLoadPreview"];
  onRemove: TaskAttachmentsStripProps["onRemove"];
}) {
  const [src, setSrc] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setSrc(null);
    setFailed(false);
    onLoadPreview(taskId, attachment.stored_path)
      .then((url) => {
        if (!cancelled) setSrc(url);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [taskId, attachment.stored_path, onLoadPreview]);

  return (
    <li className="relative w-[84px] overflow-hidden rounded-[6px] border border-[var(--border)] bg-[var(--bg-window)]">
      {src ? (
        <img
          src={src}
          alt={attachment.file_name}
          className="h-[64px] w-full object-cover"
        />
      ) : (
        <div className="flex h-[64px] items-center justify-center px-1 text-center text-ui-10 text-[var(--ink-muted)]">
          {failed ? "Unavailable" : "Loading…"}
        </div>
      )}
      <p
        className="truncate px-1 pt-0.5 text-ui-10 text-[var(--ink-secondary)]"
        title={attachment.file_name}
      >
        {attachment.file_name}
      </p>
      <p className="px-1 pb-0.5 text-ui-9h text-[var(--ink-muted)]">
        {formatFileSize(attachment.size_bytes)}
      </p>
      <button
        type="button"
        disabled={disabled}
        aria-label={`Remove ${attachment.file_name}`}
        onClick={() => void onRemove(taskId, attachment.stored_path)}
        className="absolute right-0.5 top-0.5 flex h-[18px] w-[18px] items-center justify-center rounded-full bg-black/65 text-ui-11 leading-none text-white hover:bg-black/85 disabled:opacity-40"
      >
        ×
      </button>
    </li>
  );
}

/** Thumbnails of the images attached to a task, each removable. */
export function TaskAttachmentsStrip({
  taskId,
  attachments,
  disabled = false,
  onLoadPreview,
  onRemove,
}: TaskAttachmentsStripProps) {
  if (attachments.length === 0) return null;
  return (
    <ul aria-label="Task images" className="flex shrink-0 flex-wrap gap-2">
      {attachments.map((attachment) => (
        <Thumbnail
          key={attachment.stored_path}
          taskId={taskId}
          attachment={attachment}
          disabled={disabled}
          onLoadPreview={onLoadPreview}
          onRemove={onRemove}
        />
      ))}
    </ul>
  );
}
