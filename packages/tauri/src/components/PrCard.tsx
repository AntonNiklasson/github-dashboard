import { Card } from "@/components/ui/card";
import { PrStateIcon } from "./PrStateIcon";
import { CiIcon, toCiStatus } from "./StatusBadge";
import { useState, useRef, useEffect } from "react";
import {
  ArrowRight,
  GitBranch,
  MessageSquare,
  MessageSquareWarning,
  Rocket,
  TriangleAlert,
} from "lucide-react";
import { MiddleTruncate } from "./MiddleTruncate";
import { Pill } from "./Pill";
import type { MergeStatus } from "./PrStateIcon";
import { ReviewStamp } from "./ReviewStamp";
import { Text } from "./Text";
import { TimeAgo } from "./TimeAgo";
import { truncateMiddle } from "../utils/truncate";

interface Props {
  title: string;
  url: string;
  repo: string;
  number: number;
  createdAt?: string;
  updatedAt: string;
  mergeStatus: MergeStatus;
  ciStatus: string;
  autoMerge?: boolean;
  headBranch?: string;
  baseBranch?: string;
  reviews: { approved: string[]; changesRequested: string[] };
  reviewDecision?: string | null;
  additions: number;
  deletions: number;
  commits: number;
  commentCount: number;
  focused: boolean;
  loading?: boolean;
  instanceId?: string;
  instanceLabel?: string;
  author?: string;
  authorAvatar?: string;
  editing?: boolean;
  onSaveTitle?: (title: string) => void;
  conflict?: boolean;
  unresolvedThreadCount?: number;
}

export function PrCard({
  title,
  url,
  repo,
  updatedAt,
  mergeStatus,
  ciStatus,
  autoMerge,
  headBranch,
  baseBranch,
  reviews,
  reviewDecision,
  commentCount,
  focused,
  loading,
  instanceLabel: _instanceLabel,
  authorAvatar: _authorAvatar,
  editing,
  onSaveTitle,
  conflict,
  unresolvedThreadCount,
}: Props) {
  const merged = mergeStatus === "merged";
  const [editTitle, setEditTitle] = useState(title);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setEditTitle(title);
  }, [title]);

  useEffect(() => {
    if (editing) {
      inputRef.current?.focus();
      inputRef.current?.select();
    }
  }, [editing]);

  function handleSave() {
    if (editTitle.trim() && editTitle !== title) {
      onSaveTitle?.(editTitle);
    }
  }

  function handleKeyDown(e: React.KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      handleSave();
    } else if (e.key === "Escape") {
      e.preventDefault();
      setEditTitle(title);
      onSaveTitle?.("");
    }
  }

  return (
    <Card
      className={`@container/card relative px-3 py-2 transition-colors hover:bg-accent ${
        focused && !editing
          ? "outline-3 outline-blue-500 shadow-md shadow-blue-500/25"
          : ""
      }`}
    >
      <div className="flex">
        <div className="flex shrink-0 flex-col items-center gap-1.5 pt-0.5 pr-3">
          <PrStateIcon status={mergeStatus} loading={loading} />
          <CiIcon status={merged ? null : toCiStatus(ciStatus)} />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <Text size="small" variant="secondary" className="truncate">
              {repo}
            </Text>
            <div className="ml-auto flex shrink-0 items-center gap-1">
              {reviews.approved.length > 0 && (
                <ReviewStamp kind="approved" count={reviews.approved.length} />
              )}
              {reviews.changesRequested.length > 0 && (
                <ReviewStamp
                  kind="changes-requested"
                  count={reviews.changesRequested.length}
                />
              )}
              {reviewDecision === "REVIEW_REQUIRED" &&
                reviews.approved.length > 0 && (
                  <ReviewStamp kind="missing-code-owner" />
                )}
            </div>
          </div>
          {editing ? (
            <input
              ref={inputRef}
              type="text"
              value={editTitle}
              onChange={(e) => setEditTitle(e.target.value)}
              onKeyDown={handleKeyDown}
              onBlur={handleSave}
              className="mt-1 block w-full rounded-md border border-input bg-background px-2 py-2 text-sm font-medium outline-none focus:ring-2 focus:ring-inset focus:ring-ring"
            />
          ) : (
            <a
              href={url}
              target="_blank"
              rel="noopener noreferrer"
              className="mt-0.5 block"
            >
              <Text bold>{title}</Text>
            </a>
          )}
          <div className="mt-0.5 flex items-center gap-3 text-muted-foreground">
            {!merged && conflict && (
              <Pill icon={TriangleAlert} tone="red">
                conflict
              </Pill>
            )}
            {headBranch && (
              <div className="flex min-w-0 items-center gap-1.5 font-mono">
                <GitBranch className="h-3 w-3 shrink-0" />
                <MiddleTruncate size="small" variant="secondary" max={45}>
                  {headBranch}
                </MiddleTruncate>
                {baseBranch &&
                  baseBranch !== "main" &&
                  baseBranch !== "master" && (
                    <Pill icon={ArrowRight} tone="muted">
                      <span title={baseBranch}>
                        {truncateMiddle(baseBranch, 45)}
                      </span>
                    </Pill>
                  )}
              </div>
            )}
            {!merged &&
              (unresolvedThreadCount != null && unresolvedThreadCount > 0 ? (
                <Pill icon={MessageSquareWarning} tone="amber">
                  {unresolvedThreadCount} open{" "}
                  {unresolvedThreadCount === 1 ? "thread" : "threads"}
                </Pill>
              ) : (
                commentCount > 0 && (
                  <span className="flex shrink-0 items-center gap-1">
                    <MessageSquare className="h-3 w-3" />
                    <Text size="small" variant="secondary">
                      {commentCount}
                    </Text>
                  </span>
                )
              ))}
            {!merged && autoMerge && (
              <Pill icon={Rocket} tone="green">
                auto-merge
              </Pill>
            )}
            <span className="ml-auto flex shrink-0 items-center gap-1">
              <Text size="small" variant="tertiary" className="text-[10px]">
                updated
              </Text>
              <TimeAgo date={updatedAt} className="text-[10px]" />
            </span>
          </div>
        </div>
      </div>
    </Card>
  );
}
