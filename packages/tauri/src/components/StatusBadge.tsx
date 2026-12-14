import { CheckCircle, XCircle } from "lucide-react";
import { Pill } from "./Pill";

export type CiStatus = "success" | "failure" | "pending";

export function toCiStatus(status: string): CiStatus | null {
  if (status === "success") return "success";
  if (status === "failure" || status === "error") return "failure";
  if (status === "pending") return "pending";
  return null;
}

export function StatusBadge({ status }: { status: CiStatus }) {
  switch (status) {
    case "success":
      return (
        <Pill icon={CheckCircle} tone="green">
          passing
        </Pill>
      );
    case "failure":
      return (
        <Pill icon={XCircle} tone="red">
          failing
        </Pill>
      );
    case "pending":
      return (
        <Pill tone="amber">
          <span
            className="relative flex size-3 items-center justify-center"
            aria-hidden
          >
            <span className="absolute inline-flex size-2 animate-ping rounded-full bg-amber-500 opacity-75 [animation-duration:2s]" />
            <span className="relative inline-flex size-1.5 rounded-full bg-amber-500" />
          </span>
          running checks
        </Pill>
      );
  }
}

// Fixed-size CI indicator. Always renders a slot so rows don't shift when the
// status changes or is missing.
export function CiIcon({ status }: { status: CiStatus | null }) {
  const title =
    status === "success"
      ? "Checks passing"
      : status === "failure"
        ? "Checks failing"
        : status === "pending"
          ? "Checks running"
          : "No checks";
  return (
    <span
      className="flex size-4 items-center justify-center"
      title={title}
      aria-label={title}
    >
      {status === "success" && (
        <CheckCircle className="size-3.5 text-green-600" />
      )}
      {status === "failure" && <XCircle className="size-3.5 text-red-600" />}
      {status === "pending" && (
        <span className="relative flex size-3 items-center justify-center">
          <span className="absolute inline-flex size-2.5 animate-ping rounded-full bg-amber-500 opacity-75 [animation-duration:2s]" />
          <span className="relative inline-flex size-2 rounded-full bg-amber-500" />
        </span>
      )}
      {status === null && (
        <span className="size-1.5 rounded-full bg-muted-foreground/30" />
      )}
    </span>
  );
}
