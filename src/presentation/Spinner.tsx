export type BusyActionKey =
  | "gate"
  | "launch"
  | "resume"
  | "failover"
  | "done"
  | "unblock"
  | "block"
  | "sync_quotas"
  | "update"
  | "batch"
  | "workspace";

interface SpinnerProps {
  size?: "xs" | "md";
}

export function Spinner({ size = "xs" }: SpinnerProps) {
  const dims = size === "md" ? "h-4 w-4" : "h-3 w-3";
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      fill="none"
      className={`${dims} shrink-0 animate-spin`}
    >
      <circle
        cx="12"
        cy="12"
        r="9"
        stroke="currentColor"
        strokeWidth="3"
        className="opacity-25"
      />
      <path
        d="M21 12a9 9 0 0 0-9-9"
        stroke="currentColor"
        strokeWidth="3"
        strokeLinecap="round"
        className="opacity-90"
      />
    </svg>
  );
}
