import { Gauge } from "lucide-react";
import type { BoardHealth } from "../api";

// Header gauge for the GraphQL rate limit. Shows the most-used instance; the
// tooltip lists each instance.
export function RateLimit({ health }: { health: BoardHealth[] }) {
  const known = health.filter(
    (h): h is BoardHealth & { remaining: number; limit: number } =>
      h.remaining != null && h.limit != null && h.limit > 0,
  );
  if (known.length === 0) return null;

  const used = (h: { remaining: number; limit: number }) =>
    1 - h.remaining / h.limit;
  const peak = Math.max(...known.map(used));
  const title = known
    .map((h) => {
      const reset = h.reset
        ? ` · resets ${new Date(h.reset * 1000).toLocaleTimeString()}`
        : "";
      return `${h.label}: ${h.remaining.toLocaleString()}/${h.limit.toLocaleString()} left${reset}`;
    })
    .join("\n");

  return (
    <span
      className="flex items-center gap-1.5 tabular-nums"
      title={title}
      aria-label={`Rate limit: ${Math.round(peak * 100)}% used`}
    >
      <Gauge className="size-3.5 shrink-0" aria-hidden />
      <span className="inline-block h-1.5 w-8 overflow-hidden rounded-full bg-muted">
        <span
          className={`block h-full ${peak > 0.8 ? "bg-amber-500" : "bg-emerald-500"}`}
          style={{ width: `${Math.max(peak * 100, peak > 0 ? 2 : 0)}%` }}
        />
      </span>
    </span>
  );
}
