import { openUrl } from "@tauri-apps/plugin-opener";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  backend,
  normalizePr,
  type Board,
  type BoardItem,
  type ConfigStatus,
} from "./api";
import { ActionMenu, type Action } from "./components/ActionMenu";
import { PrList } from "./components/PrList";
import { PrPanel } from "./components/PrPanel";
import { RateLimit } from "./components/RateLimit";
import { WhichKey, type KeyGroup } from "./components/WhichKey";
import { useChords } from "./use-chords";
import type { PR } from "./types";

interface FocusedItem {
  pr: PR;
  item: BoardItem;
}

// How long an action/error message stays visible.
const MESSAGE_MS = 5000;

export function App() {
  const [board, setBoard] = useState<Board | null>(null);
  const [status, setStatus] = useState<ConfigStatus | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(true);
  const [focusIndex, setFocusIndex] = useState(0);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [actionMenu, setActionMenu] = useState<FocusedItem | null>(null);
  const [togglingDraftId, setTogglingDraftId] = useState<PR["id"]>();
  // null shows all instances; otherwise the label of the one instance shown.
  const [activeInstance, setActiveInstance] = useState<string | null>(null);

  const instanceLabels = useMemo(
    () => status?.instances.map((i) => i.label) ?? [],
    [status],
  );

  const prs = useMemo(() => {
    if (!board) return [];
    return board.items
      .filter((item) => !activeInstance || item.label === activeInstance)
      .map((item) => normalizePr(item, item.instance, item.label))
      .sort((a, b) => Date.parse(b.updatedAt) - Date.parse(a.updatedAt));
  }, [board, activeInstance]);

  const clampedFocusIndex =
    prs.length > 0 ? Math.min(focusIndex, prs.length - 1) : 0;

  const itemsByKey = useMemo(() => {
    const map = new Map<string, BoardItem>();
    for (const item of board?.items ?? []) {
      map.set(`${item.instance}:${item.data.id}`, item);
    }
    return map;
  }, [board]);

  const selected = useMemo((): FocusedItem | null => {
    if (!selectedKey) return null;
    const item = itemsByKey.get(selectedKey);
    if (!item) return null;
    const pr =
      prs.find((p) => `${p.instanceId}:${p.id}` === selectedKey) ??
      normalizePr(item, item.instance, item.label);
    return { pr, item };
  }, [selectedKey, itemsByKey, prs]);

  const refresh = useCallback((fresh: boolean) => {
    setBusy(true);
    backend
      .board(fresh)
      .then(setBoard)
      .catch((e) => setMessage(String(e)))
      .finally(() => setBusy(false));
  }, []);

  useEffect(() => {
    const unlistenBoard = backend.onBoard((b) => {
      setBoard(b);
      setBusy(false);
    });
    const unlistenError = backend.onSyncError((m) => setMessage(m));
    backend
      .config()
      .then(setStatus)
      .catch((e) => setMessage(String(e)));
    refresh(false);
    return () => {
      void unlistenBoard.then((f) => f());
      void unlistenError.then((f) => f());
    };
  }, [refresh]);

  useEffect(() => {
    if (!message) return;
    const t = setTimeout(() => setMessage(null), MESSAGE_MS);
    return () => clearTimeout(t);
  }, [message]);

  const focusedItem = useCallback(
    (index: number): FocusedItem | null => {
      const pr = prs[index];
      if (!pr) return null;
      const item = itemsByKey.get(`${pr.instanceId}:${pr.id}`);
      return item ? { pr, item } : null;
    },
    [prs, itemsByKey],
  );

  const runAction = useCallback(async (item: BoardItem, action: string) => {
    try {
      await backend.action(item, action);
      setMessage(`${action}: done`);
    } catch (e) {
      setMessage(String(e));
    }
  }, []);

  const cycleInstance = useCallback(() => {
    const order = [null, ...instanceLabels];
    const next = order[(order.indexOf(activeInstance) + 1) % order.length];
    setActiveInstance(next ?? null);
    setFocusIndex(0);
  }, [instanceLabels, activeInstance]);

  const openInT3 = useCallback((pr: PR) => {
    openUrl(t3RebaseLink(pr)).catch((err: unknown) =>
      setMessage(`Could not open T3 Code: ${String(err)}`),
    );
  }, []);

  const yank = useCallback((label: string, text: string, html?: string) => {
    const items: Record<string, Blob> = {
      "text/plain": new Blob([text], { type: "text/plain" }),
    };
    if (html) items["text/html"] = new Blob([html], { type: "text/html" });
    navigator.clipboard
      .write([new ClipboardItem(items)])
      .then(() => setMessage(`Copied ${label}`))
      .catch((err: unknown) => setMessage(`Copy failed: ${String(err)}`));
  }, []);

  const yankGroup = useMemo((): KeyGroup => {
    const target = () => (selected ?? focusedItem(clampedFocusIndex))?.pr;
    const bind = (
      key: string,
      label: string,
      make: (pr: PR) => [string, string?],
    ) => ({
      key,
      label,
      action: () => {
        const pr = target();
        if (pr) yank(label, ...make(pr));
      },
    });
    return {
      prefix: "y",
      label: "Yank",
      bindings: [
        bind("r", "review request", reviewRequest),
        bind("b", "branch", (pr) => [pr.headBranch]),
        bind("n", "number", (pr) => [`#${pr.number}`]),
        bind("u", "url", (pr) => [pr.url]),
        bind("t", "title", (pr) => [pr.title]),
        bind("m", "markdown link", (pr) => [
          `[${pr.title}](${pr.url})`,
          `<a href="${escapeHtml(pr.url)}">${escapeHtml(pr.title)}</a>`,
        ]),
        bind("c", "checkout command", (pr) => [`gh pr checkout ${pr.url}`]),
      ],
    };
  }, [selected, clampedFocusIndex, focusedItem, yank]);

  const chords = useChords([yankGroup], actionMenu != null);

  const actionsFor = useCallback(
    ({ item, pr }: FocusedItem): Action[] => [
      {
        label: pr.draft ? "Mark ready for review" : "Convert to draft",
        key: "d",
        onSelect: async () => {
          setTogglingDraftId(pr.id);
          try {
            await runAction(item, "draft");
          } finally {
            setTogglingDraftId(undefined);
          }
        },
      },
      {
        label: pr.autoMerge ? "Disable auto-merge" : "Enable auto-merge",
        key: "a",
        confirm: pr.autoMerge ? "Disable auto-merge?" : "Enable auto-merge?",
        onSelect: () => runAction(item, "auto"),
      },
      {
        label: "Approve",
        key: "v",
        confirm: "Approve this PR?",
        onSelect: () => runAction(item, "approve"),
      },
      {
        label: "Hide until updated",
        key: "h",
        onSelect: () => runAction(item, "dismiss"),
      },
      {
        label: "Open in browser",
        key: "o",
        onSelect: () => openUrl(pr.url),
      },
      {
        label: "Rebase in T3 Code",
        key: "t",
        onSelect: () => openInT3(pr),
      },
      {
        label: "Switch instance",
        key: "i",
        onSelect: cycleInstance,
      },
    ],
    [runAction, cycleInstance, openInT3],
  );

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement) return;
      if (actionMenu) return;
      if (chords.handleKey(e.key)) {
        e.preventDefault();
        return;
      }
      switch (e.key) {
        case "j":
        case "ArrowDown":
          if (selected) return;
          setFocusIndex((i) => Math.min(i + 1, Math.max(prs.length - 1, 0)));
          e.preventDefault();
          break;
        case "k":
        case "ArrowUp":
          if (selected) return;
          setFocusIndex((i) => Math.max(i - 1, 0));
          e.preventDefault();
          break;
        case "Enter": {
          if (selected) return;
          const item = focusedItem(clampedFocusIndex);
          if (item)
            setSelectedKey(`${item.item.instance}:${item.item.data.id}`);
          e.preventDefault();
          break;
        }
        case "o": {
          const item = selected ?? focusedItem(clampedFocusIndex);
          if (item) void openUrl(item.pr.url);
          e.preventDefault();
          break;
        }
        case "t": {
          const item = selected ?? focusedItem(clampedFocusIndex);
          if (item) openInT3(item.pr);
          e.preventDefault();
          break;
        }
        case "i":
          cycleInstance();
          e.preventDefault();
          break;
        case "r":
          refresh(true);
          e.preventDefault();
          break;
        case "?":
          setActionMenu(selected ?? focusedItem(clampedFocusIndex));
          e.preventDefault();
          break;
        case "Escape":
          setSelectedKey(null);
          break;
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [
    prs.length,
    clampedFocusIndex,
    focusedItem,
    selected,
    actionMenu,
    chords,
    refresh,
    cycleInstance,
    openInT3,
  ]);

  // Keyboard-only app: block all pointer input except the header drag region.
  return (
    <div className="pointer-events-none flex h-dvh flex-col bg-background text-foreground select-none">
      <header
        data-tauri-drag-region
        className="flex h-10 shrink-0 items-center gap-2 border-b bg-background pr-4 pl-24 pointer-events-auto"
      >
        <h1 className="text-sm font-semibold">My Work</h1>
        <span className="text-xs text-muted-foreground">
          {status ? (activeInstance ?? instanceLabels.join(" · ")) : "Loading…"}
        </span>
        <span className="ml-auto flex items-center gap-2 text-xs text-muted-foreground">
          {busy && <span>Syncing…</span>}
          {/* Show only problems per instance; a healthy sync shows nothing. */}
          {!busy &&
            board?.health
              .filter((h) => h.message !== "Up to date")
              .map((h) => (
                <span key={h.label} title={h.message}>
                  {h.label}: {h.message}
                </span>
              ))}
          {board && <RateLimit health={board.health} />}
        </span>
      </header>
      {status?.error && (
        <p className="px-4 py-2 text-sm text-destructive">{status.error}</p>
      )}
      {message && (
        <p className="px-4 py-2 text-sm text-muted-foreground">{message}</p>
      )}
      <main className="min-h-0 flex-1 overflow-y-auto px-3 pt-3 pb-8">
        <PrList
          prs={prs}
          focusIndex={clampedFocusIndex}
          isFocusedSection={!selected}
          togglingDraftId={togglingDraftId}
        />
      </main>
      {selected && (
        <div className="fixed inset-0 z-40 bg-background">
          <PrPanel
            pr={{ ...selected.pr, instanceId: selected.item.instance }}
            onOpenActionMenu={() => setActionMenu(selected)}
            actionMenuOpen={actionMenu?.pr.id === selected.pr.id}
            onClose={() => setSelectedKey(null)}
          />
        </div>
      )}
      {chords.showPopup && chords.activeGroup && (
        <WhichKey group={chords.activeGroup} onClose={chords.cancel} />
      )}
      {actionMenu && (
        <ActionMenu
          actions={actionsFor(actionMenu)}
          onClose={() => setActionMenu(null)}
        />
      )}
    </div>
  );
}

// Deep link that opens a new T3 Code thread on the PR with a prefilled prompt.
function t3RebaseLink(pr: PR): string {
  const base = pr.baseBranch ?? "the base branch";
  const prompt = [
    `Rebase ${pr.url} onto the latest \`${base}\`.`,
    "Resolve any conflicts, run typecheck and tests,",
    "then push with --force-with-lease.",
  ].join(" ");
  // T3 Code reads only github.com PR URLs. For other hosts (GitHub
  // Enterprise), send the prompt alone; it already holds the PR URL.
  const onGithubCom = /^https:\/\/github\.com\/[^/]+\/[^/]+\/pull\/\d+/.test(
    pr.url,
  );
  const params = new URLSearchParams(
    onGithubCom ? { pr: pr.url, prompt } : { prompt },
  );
  return `t3code://new?${params.toString()}`;
}

// Same format as the review-request script: title link, then a stats line.
function reviewRequest(pr: PR): [string, string] {
  const plural = (n: number, word: string) =>
    `${n} ${word}${n === 1 ? "" : "s"}`;
  const stats = `+${pr.additions}/−${pr.deletions} · ${plural(pr.commits, "commit")} · ${plural(pr.changedFiles, "file")} changed`;
  return [
    `[${pr.title}](${pr.url})\n${stats}`,
    `<a href="${escapeHtml(pr.url)}">${escapeHtml(pr.title)}</a><br>${escapeHtml(stats)}`,
  ];
}

function escapeHtml(s: string): string {
  return s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}
