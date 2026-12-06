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
  const [selected, setSelected] = useState<FocusedItem | null>(null);
  const [actionMenu, setActionMenu] = useState<FocusedItem | null>(null);
  const [togglingDraftId, setTogglingDraftId] = useState<PR["id"]>();

  const prs = useMemo(() => {
    if (!board) return [];
    return board.items
      .map((item) => normalizePr(item, item.instance, item.label))
      .sort((a, b) => Date.parse(b.updatedAt) - Date.parse(a.updatedAt));
  }, [board]);

  const itemsByKey = useMemo(() => {
    const map = new Map<string, BoardItem>();
    for (const item of board?.items ?? []) {
      map.set(`${item.instance}:${item.data.number}`, item);
    }
    return map;
  }, [board]);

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
      const item = itemsByKey.get(`${pr.instanceId}:${pr.number}`);
      return item ? { pr, item } : null;
    },
    [prs, itemsByKey],
  );

  const runAction = useCallback(async (item: BoardItem, action: string) => {
    try {
      await backend.action(item, action);
      setMessage(`${action}: done`);
      setBoard(await backend.board(false));
    } catch (e) {
      setMessage(String(e));
    }
  }, []);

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
        label: pr.autoMerge ? "Disable auto-merge" : "Enable squash auto-merge",
        key: "a",
        confirm: "auto-merge",
        onSelect: () => runAction(item, "auto"),
      },
      {
        label: "Approve",
        key: "v",
        confirm: "approve",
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
    ],
    [runAction],
  );

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement) return;
      switch (e.key) {
        case "j":
        case "ArrowDown":
          setFocusIndex((i) => Math.min(i + 1, Math.max(prs.length - 1, 0)));
          e.preventDefault();
          break;
        case "k":
        case "ArrowUp":
          setFocusIndex((i) => Math.max(i - 1, 0));
          e.preventDefault();
          break;
        case "Enter": {
          const item = focusedItem(focusIndex);
          if (item) setSelected(item);
          e.preventDefault();
          break;
        }
        case "o": {
          const item = selected ?? focusedItem(focusIndex);
          if (item) void openUrl(item.pr.url);
          e.preventDefault();
          break;
        }
        case "r":
          refresh(true);
          e.preventDefault();
          break;
        case "?":
          setActionMenu(focusedItem(focusIndex));
          e.preventDefault();
          break;
        case "Escape":
          if (actionMenu) setActionMenu(null);
          else setSelected(null);
          break;
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [prs.length, focusIndex, focusedItem, selected, actionMenu, refresh]);

  return (
    <div className="min-h-dvh bg-background text-foreground">
      <header className="flex items-center gap-2 border-b px-4 py-2">
        <h1 className="text-sm font-semibold">My Work</h1>
        <span className="text-xs text-muted-foreground">
          {status
            ? status.instances.map((i) => i.label).join(" · ")
            : "Loading…"}
        </span>
        <span className="ml-auto flex items-center gap-2 text-xs text-muted-foreground">
          {busy && <span>Syncing…</span>}
          {!busy &&
            board?.health.map((h) => (
              <span key={h.label} title={h.message}>
                {h.message === "Up to date" ? "✓" : h.message}
              </span>
            ))}
        </span>
      </header>
      {status?.error && (
        <p className="px-4 py-2 text-sm text-destructive">{status.error}</p>
      )}
      {message && (
        <p className="px-4 py-2 text-sm text-muted-foreground">{message}</p>
      )}
      <main className="px-3 pb-8">
        <PrList
          prs={prs}
          focusIndex={focusIndex}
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
            onClose={() => setSelected(null)}
          />
        </div>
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
