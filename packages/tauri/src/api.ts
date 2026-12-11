// Bridge to the Rust sync engine through Tauri commands and events.
//
// The Rust engine (src-tauri/src) owns configuration, the SQLite cache and all
// GitHub access. It publishes a full board snapshot on every sync cycle via
// the `board` event; `sync-error` carries failures that keep the last snapshot.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { PR } from "./types";

export interface BoardItem {
  instance: string;
  label: string;
  data: RawPrNode;
}

export interface BoardHealth {
  label: string;
  message: string;
  updated: number;
  remaining: number | null;
  limit: number | null;
  reset: number | null;
}

export interface Board {
  items: BoardItem[];
  health: BoardHealth[];
}

export interface ConfigStatus {
  path: string;
  instances: { host: string; label: string }[];
  error?: string;
}

// Shape of the GraphQL PR nodes the Rust engine emits (see SEARCH in engine.rs).
interface RawPrNode {
  id: string;
  number: number;
  title: string;
  body?: string | null;
  url: string;
  createdAt: string;
  updatedAt: string;
  isDraft: boolean;
  mergeable: string;
  mergeStateStatus: string;
  reviewDecision: string | null;
  additions: number;
  deletions: number;
  changedFiles?: number;
  headRefName: string;
  baseRefName: string;
  author?: { login: string } | null;
  repository: { nameWithOwner: string; autoMergeAllowed: boolean };
  commits: {
    totalCount: number;
    nodes: {
      commit: { oid: string; statusCheckRollup: { state: string } | null };
    }[];
  };
  reviews: {
    nodes: { state: string; author?: { login: string } | null }[];
  };
  reviewThreads: {
    nodes: { isResolved: boolean; comments: { totalCount: number } }[];
  };
  autoMergeRequest: { enabledAt: string } | null;
  mergeQueueEntry: { id: string } | null;
  labels: { nodes: { name: string }[] };
  comments: { totalCount: number };
}

export const backend = {
  board: (fresh = false) => invoke<Board>("board", { fresh }),
  config: () => invoke<ConfigStatus>("config_status_command"),
  details: (item: BoardItem) =>
    invoke<Details>("details", { instance: item.instance, item }),
  action: async (item: BoardItem, action: string, comment?: unknown) => {
    await invoke<void>("action", {
      instance: item.instance,
      item,
      action,
      comment: comment ?? null,
    });
    detailsCache.delete(detailsKey(item));
  },
  onBoard: (cb: (board: Board) => void) =>
    listen<Board>("board", (e) => cb(e.payload)),
  onSyncError: (cb: (message: string) => void) =>
    listen<string>("sync-error", (e) => cb(e.payload)),
};

// ---- Detail payloads -------------------------------------------------------

interface RawComment {
  id: number;
  user?: { login: string } | null;
  body: string;
  created_at: string;
  path?: string | null;
  line?: number | null;
  original_line?: number | null;
  in_reply_to_id?: number | null;
}

export interface Comment {
  id: number;
  author: string;
  body: string;
  createdAt: string;
  path: string | null;
  line: number | null;
  inReplyToId: number | null;
}

interface RawFile {
  filename: string;
  status: string;
  patch?: string | null;
}

export interface DiffFile {
  path: string;
  status: string;
  lines: {
    kind: "hunk" | "context" | "add" | "delete";
    text: string;
    hunk: number;
    oldLine?: number;
    newLine?: number;
  }[];
}

interface Details {
  headSha: string;
  comments: RawComment[];
  reviews: RawComment[];
  files: RawFile[];
}

// Ported from packages/sync/src/providers/github/reviewDiff.ts (parsePatch).
export function parsePatch(patch: string): DiffFile["lines"] {
  const lines: DiffFile["lines"] = [];
  let oldLine = 0;
  let newLine = 0;
  let hunk = 0;
  for (const text of patch.split("\n")) {
    const header = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(text);
    if (header) {
      oldLine = Number(header[1]);
      newLine = Number(header[2]);
      hunk++;
      lines.push({ kind: "hunk", hunk, text });
    } else if (hunk && text.startsWith("+")) {
      lines.push({
        kind: "add",
        hunk,
        text: text.slice(1),
        newLine: newLine++,
      });
    } else if (hunk && text.startsWith("-")) {
      lines.push({
        kind: "delete",
        hunk,
        text: text.slice(1),
        oldLine: oldLine++,
      });
    } else if (hunk && text.startsWith(" ")) {
      lines.push({
        kind: "context",
        hunk,
        text: text.slice(1),
        oldLine: oldLine++,
        newLine: newLine++,
      });
    }
    // Ignore the final empty line and "\ No newline at end of file" markers.
  }
  return lines;
}

// PrPanel queries the diff and comments concurrently; reuse one details
// fetch per item within a short window instead of hitting GitHub twice.
const detailsCache = new Map<string, { at: number; value: Promise<Details> }>();
const DETAILS_TTL_MS = 10_000;

function detailsKey(item: BoardItem): string {
  return `${item.instance}:${item.data.repository.nameWithOwner}#${item.data.number}`;
}

function cachedDetails(item: BoardItem): Promise<Details> {
  const now = Date.now();
  const key = detailsKey(item);
  const hit = detailsCache.get(key);
  if (hit && now - hit.at < DETAILS_TTL_MS) return hit.value;

  for (const [k, entry] of detailsCache) {
    if (now - entry.at >= DETAILS_TTL_MS) detailsCache.delete(k);
  }

  const value = backend.details(item).catch((err) => {
    const current = detailsCache.get(key);
    if (current?.value === value) detailsCache.delete(key);
    throw err;
  });
  detailsCache.set(key, { at: now, value });
  return value;
}

// PrPanel talks to the same endpoint-style API as the web client; rebuild a
// minimal board item from its coordinates. The engine only needs the repo and
// number for details and actions.
function itemRef(instanceId: string, repo: string, number: number): BoardItem {
  return {
    instance: instanceId,
    label: "",
    data: { number, repository: { nameWithOwner: repo } } as RawPrNode,
  };
}

export const api = {
  prDiff: (instanceId: string, repo: string, prNumber: number) =>
    prDiff(itemRef(instanceId, repo, prNumber)),
  prComments: (instanceId: string, repo: string, prNumber: number) =>
    prComments(itemRef(instanceId, repo, prNumber)),
};

export async function prComments(item: BoardItem): Promise<Comment[]> {
  const details = await cachedDetails(item);
  const conversation: Comment[] = details.comments.map((c) => ({
    id: c.id,
    author: c.user?.login ?? "unknown",
    body: c.body,
    createdAt: c.created_at,
    path: null,
    line: null,
    inReplyToId: null,
  }));
  const review: Comment[] = details.reviews.map((c) => ({
    id: c.id,
    author: c.user?.login ?? "unknown",
    body: c.body,
    createdAt: c.created_at,
    path: c.path ?? null,
    line: c.line ?? c.original_line ?? null,
    inReplyToId: c.in_reply_to_id ?? null,
  }));
  return conversation
    .concat(review)
    .sort((a, b) => Date.parse(a.createdAt) - Date.parse(b.createdAt));
}

export async function prDiff(item: BoardItem): Promise<{
  headSha: string;
  files: DiffFile[];
}> {
  const details = await cachedDetails(item);
  return {
    headSha: details.headSha,
    files: details.files.map((f) => ({
      path: f.filename,
      status: f.status,
      lines: f.patch ? parsePatch(f.patch) : [],
    })),
  };
}

// ---- Board -> normalized PRs ----------------------------------------------

// Ported from packages/sync/src/providers/github/normalize.ts.
export function normalizePr(
  item: BoardItem,
  instanceId: string,
  instanceLabel: string,
): PR {
  const n = item.data;
  const latest = new Map<string, string>();
  for (const r of n.reviews.nodes) {
    if (!r.author?.login) continue;
    if (r.state === "COMMENTED") continue;
    latest.set(r.author.login, r.state);
  }
  const approved: string[] = [];
  const changesRequested: string[] = [];
  for (const [user, state] of latest) {
    if (state === "APPROVED") approved.push(user);
    if (state === "CHANGES_REQUESTED") changesRequested.push(user);
  }
  const ci = (() => {
    switch (n.commits.nodes[0]?.commit.statusCheckRollup?.state) {
      case "SUCCESS":
        return "success";
      case "FAILURE":
      case "ERROR":
        return "failure";
      case "PENDING":
      case "EXPECTED":
        return "pending";
      default:
        return "unknown";
    }
  })();
  const reviewCommentCount = n.reviewThreads.nodes.reduce(
    (sum, t) => sum + t.comments.totalCount,
    0,
  );
  return {
    id: n.id,
    number: n.number,
    title: n.title,
    body: n.body ?? "",
    url: n.url,
    repo: n.repository.nameWithOwner,
    createdAt: n.createdAt,
    updatedAt: n.updatedAt,
    author: n.author?.login ?? "unknown",
    authorAvatar: "",
    draft: n.isDraft,
    ciStatus: ci,
    inMergeQueue: n.mergeQueueEntry != null,
    autoMerge: n.autoMergeRequest != null,
    autoMergeAllowed: n.repository.autoMergeAllowed,
    headBranch: n.headRefName,
    baseBranch: n.baseRefName,
    reviews: { approved, changesRequested },
    reviewDecision: n.reviewDecision,
    mergeStateStatus: n.mergeStateStatus,
    unresolvedThreadCount: n.reviewThreads.nodes.filter((t) => !t.isResolved)
      .length,
    additions: n.additions,
    deletions: n.deletions,
    changedFiles: n.changedFiles ?? 0,
    commits: n.commits.totalCount,
    commentCount: n.comments.totalCount + reviewCommentCount,
    labels: n.labels.nodes.map((l) => l.name),
    mergeable:
      n.mergeable === "MERGEABLE"
        ? true
        : n.mergeable === "CONFLICTING"
          ? false
          : null,
    instanceId,
    instanceLabel,
  };
}
