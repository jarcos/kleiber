import { useMemo, useState, type FormEvent } from "react";
import {
  formatWaitingQuestion,
  type NeedsInputFilter,
} from "../domain/godMode";
import type { UnifiedInboxItem } from "../domain/lead";

interface InboxViewProps {
  items: UnifiedInboxItem[];
  onAnswerInput: (requestId: string, answer: string) => Promise<void>;
  onUnblockTask: (taskId: string) => Promise<void>;
  onMarkDone: (taskId: string) => Promise<void>;
  onRequeueExhausted: () => Promise<void>;
  onOpenInProject: (projectId: string, taskId: string) => void;
}

const FILTERS: { id: NeedsInputFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "decision", label: "Decisions" },
  { id: "gate", label: "Gate failed" },
  { id: "quota", label: "Quota" },
];

const BADGE_LABEL: Record<UnifiedInboxItem["category"], string> = {
  decision: "Decision",
  gate: "Gate failed",
  quota: "Quota paused",
};

const BADGE_TONE: Record<UnifiedInboxItem["category"], string> = {
  decision: "text-[var(--amber)]",
  gate: "text-[var(--red)]",
  quota: "text-[var(--ink-muted)]",
};

const BUTTON =
  "h-[30px] rounded-[5px] border border-[var(--border)] bg-[var(--bg-hover)] px-3 text-ui-12 font-medium text-[var(--ink-primary)] hover:border-[var(--border-hover)] disabled:opacity-40";

function InboxCard({
  item,
  onAnswerInput,
  onUnblockTask,
  onMarkDone,
  onOpenInProject,
}: {
  item: UnifiedInboxItem;
  onAnswerInput: (requestId: string, answer: string) => Promise<void>;
  onUnblockTask: (taskId: string) => Promise<void>;
  onMarkDone: (taskId: string) => Promise<void>;
  onOpenInProject: (projectId: string, taskId: string) => void;
}) {
  const [reply, setReply] = useState("");
  const [expanded, setExpanded] = useState(false);
  const formatted = useMemo(
    () => formatWaitingQuestion(item.summary),
    [item.summary],
  );

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!item.inputRequest || !reply.trim()) return;
    await onAnswerInput(item.inputRequest.id, reply.trim());
    setReply("");
  }

  return (
    <li className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-4">
      <div className="flex flex-wrap items-center justify-between gap-2 text-ui-12">
        <div className="min-w-0 truncate">
          <span className={`font-semibold ${BADGE_TONE[item.category]}`}>
            {BADGE_LABEL[item.category]}
          </span>{" "}
          · <span className="text-[var(--ink-secondary)]">{item.projectName}</span>{" "}
          ·{" "}
          <button
            type="button"
            onClick={() => onOpenInProject(item.task.project_id, item.task.id)}
            className="font-semibold text-[var(--ink-primary)] hover:underline"
          >
            {item.task.title}
          </button>
        </div>
        <button
          type="button"
          onClick={() => onOpenInProject(item.task.project_id, item.task.id)}
          className="shrink-0 text-ui-11 text-[var(--blue)] hover:underline"
        >
          Open in {item.projectName} ↗
        </button>
      </div>

      <p className="mt-2 whitespace-pre-wrap text-ui-12 leading-relaxed text-[var(--ink-secondary)]">
        {expanded ? formatted.full : formatted.preview}
      </p>
      {formatted.truncated && (
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          className="mt-1 text-ui-11 text-[var(--blue)] hover:underline"
        >
          {expanded ? "Show less" : "Expand details"}
        </button>
      )}

      {item.inputRequest ? (
        <form onSubmit={submit} className="mt-3 flex flex-wrap gap-2">
          <input
            aria-label={`Inbox reply for ${item.task.id}`}
            value={reply}
            onChange={(e) => setReply(e.target.value)}
            placeholder={
              item.hasLiveTerminal
                ? "Reply directly to the live subagent terminal..."
                : "Your answer; re-queues the task with it..."
            }
            className="min-w-[200px] flex-1 rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] px-2.5 py-1.5 text-ui-12 text-[var(--ink-primary)]"
          />
          <button
            type="submit"
            disabled={!reply.trim()}
            className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)] disabled:opacity-40"
          >
            {item.hasLiveTerminal ? "Reply & Send" : "Answer & Re-queue"}
          </button>
          <button
            type="button"
            onClick={() => void onMarkDone(item.task.id)}
            className={BUTTON}
          >
            Mark Done
          </button>
        </form>
      ) : item.waitsInTerminal ? (
        <div className="mt-3">
          <button
            type="button"
            onClick={() => onOpenInProject(item.task.project_id, item.task.id)}
            className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
          >
            Answer in terminal
          </button>
        </div>
      ) : (
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void onUnblockTask(item.task.id)}
            className="h-[30px] rounded-[5px] bg-[var(--btn-primary-bg)] px-3 text-ui-12 font-medium text-[var(--btn-primary-ink)] hover:bg-[var(--btn-primary-hover)]"
          >
            Unblock &amp; Ready
          </button>
          <button
            type="button"
            onClick={() => void onMarkDone(item.task.id)}
            className={BUTTON}
          >
            Mark Done
          </button>
        </div>
      )}
    </li>
  );
}

/** Unified Inbox replacing the separate Decisions and God Mode waiting lists. */
export function InboxView({
  items,
  onAnswerInput,
  onUnblockTask,
  onMarkDone,
  onRequeueExhausted,
  onOpenInProject,
}: InboxViewProps) {
  const [filter, setFilter] = useState<NeedsInputFilter>("all");

  const filtered = useMemo(
    () =>
      filter === "all" ? items : items.filter((item) => item.category === filter),
    [filter, items],
  );
  const exhaustedCount = items.filter((i) => i.category === "quota").length;

  return (
    <main className="flex h-full min-w-0 flex-col bg-[var(--bg-stage)]">
      <header className="flex h-[52px] shrink-0 items-center justify-between gap-3 border-b border-[var(--border)] px-6">
        <div className="flex items-center gap-2 text-ui-13 font-medium text-[var(--ink-body)]">
          <span>Kleiber</span>
          <span>/</span>
          <h1 className="font-semibold text-[var(--ink-primary)]">
            Inbox
          </h1>
          <span className="kleiber-mono ml-1 text-ui-11 text-[var(--amber)]">
            {items.length}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div
            role="group"
            aria-label="Filter inbox items"
            className="inline-flex rounded-[5px] border border-[var(--border)] bg-[var(--bg-window)] p-0.5"
          >
            {FILTERS.map((opt) => (
              <button
                key={opt.id}
                type="button"
                onClick={() => setFilter(opt.id)}
                className={`rounded-[3px] px-2.5 py-0.5 text-ui-11 transition ${
                  filter === opt.id
                    ? "bg-[var(--bg-active-row)] font-medium text-[var(--ink-primary)]"
                    : "text-[var(--ink-muted)] hover:text-[var(--ink-secondary)]"
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>
          {exhaustedCount > 0 && (
            <button
              type="button"
              onClick={() => void onRequeueExhausted()}
              className={BUTTON}
            >
              Re-queue all exhausted ({exhaustedCount})
            </button>
          )}
        </div>
      </header>

      <div className="flex-1 overflow-y-auto px-6 py-5">
        <div className="mx-auto max-w-3xl space-y-4">
          <p className="text-ui-12 text-[var(--ink-body)]">
            Every decision, failed <code className="kleiber-mono">.gate</code>,
            and subagent question across your projects in one place. Replies to
            live subagents go straight into their terminal.
          </p>

          {filtered.length === 0 ? (
            <div className="rounded-[10px] border border-[var(--border)] bg-[var(--bg-sidebar)] p-8 text-center">
              <p className="text-ui-13 font-medium text-[var(--ink-primary)]">
                Inbox clear
              </p>
              <p className="mt-1 text-ui-12 text-[var(--ink-muted)]">
                No subagents or tasks are waiting on you right now.
              </p>
            </div>
          ) : (
            <ul className="space-y-3" aria-label="Unified inbox items">
              {filtered.map((item) => (
                <InboxCard
                  key={item.task.id}
                  item={item}
                  onAnswerInput={onAnswerInput}
                  onUnblockTask={onUnblockTask}
                  onMarkDone={onMarkDone}
                  onOpenInProject={onOpenInProject}
                />
              ))}
            </ul>
          )}
        </div>
      </div>
    </main>
  );
}
