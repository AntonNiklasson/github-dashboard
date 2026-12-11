import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { useCallback, useEffect, useRef, useState } from "react";

export interface Action {
  label: string;
  key: string;
  onSelect: () => void | Promise<void>;
  confirm?: string;
}

interface Props {
  actions: Action[];
  onClose: () => void;
}

export function ActionMenu({ actions, onClose }: Props) {
  const [focusIdx, setFocusIdx] = useState(0);
  const [confirming, setConfirming] = useState<Action | null>(null);
  const [loading, setLoading] = useState(false);
  const runningRef = useRef(false);

  const runAction = useCallback(
    async (action: Action) => {
      if (runningRef.current) return;
      runningRef.current = true;
      setLoading(true);
      try {
        await action.onSelect();
      } finally {
        setLoading(false);
        onClose();
      }
    },
    [onClose],
  );

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();

      if (runningRef.current) return;

      if (confirming) {
        if (e.key === "y" || e.key === "Enter") {
          void runAction(confirming);
        } else {
          setConfirming(null);
        }
        return;
      }

      switch (e.key) {
        case "j":
        case "ArrowDown":
          setFocusIdx((i) => Math.min(i + 1, actions.length - 1));
          break;
        case "k":
        case "ArrowUp":
          setFocusIdx((i) => Math.max(i - 1, 0));
          break;
        case "Enter": {
          const action = actions[focusIdx];
          if (!action) break;
          if (action.confirm) {
            setConfirming(action);
          } else {
            void runAction(action);
          }
          break;
        }
        case "Escape":
          onClose();
          break;
        default:
          for (const action of actions) {
            if (e.key === action.key) {
              if (action.confirm) {
                setConfirming(action);
              } else {
                void runAction(action);
              }
              return;
            }
          }
          break;
      }
    };

    window.addEventListener("keydown", handler, { capture: true });
    return () =>
      window.removeEventListener("keydown", handler, { capture: true });
  }, [actions, focusIdx, confirming, onClose, runAction]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
      onClick={() => {
        if (!runningRef.current) onClose();
      }}
    >
      <Card
        className="w-full max-w-xs p-2"
        onClick={(e) => e.stopPropagation()}
      >
        {confirming ? (
          <div className="p-3 text-center">
            <p className="text-sm">{confirming.confirm}</p>
            {loading ? (
              <p className="mt-3 text-sm text-muted-foreground">Working...</p>
            ) : (
              <div className="mt-3 flex justify-center gap-2">
                <Button size="sm" onClick={() => runAction(confirming)}>
                  Yes (y)
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setConfirming(null)}
                >
                  Cancel
                </Button>
              </div>
            )}
          </div>
        ) : (
          <ul>
            {actions.map((action, i) => (
              <li key={action.key}>
                <button
                  onClick={() => {
                    if (action.confirm) {
                      setConfirming(action);
                    } else {
                      runAction(action);
                    }
                  }}
                  className={`flex w-full items-center justify-between rounded-md px-3 py-2 text-sm transition-colors ${
                    focusIdx === i
                      ? "bg-accent text-accent-foreground"
                      : "text-foreground hover:bg-accent/50"
                  }`}
                >
                  <span>{action.label}</span>
                  <kbd className="rounded bg-muted px-1.5 py-0.5 text-xs text-muted-foreground">
                    {action.key}
                  </kbd>
                </button>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}
