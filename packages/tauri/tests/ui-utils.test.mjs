import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { normalizePr, parsePatch } from "../src/api.ts";
import { buildThreads } from "../src/pr-comment-threads.ts";
import { truncateMiddle } from "../src/utils/truncate.ts";

describe("parsePatch", () => {
  it("parses hunks, line numbers, and ignores no-newline markers", () => {
    const patch = [
      "@@ -10,3 +10,4 @@ fn main() {",
      " let a = 1;",
      "-let b = 2;",
      "+let b = 3;",
      "+let c = 4;",
      "\\ No newline at end of file",
    ].join("\n");

    const lines = parsePatch(patch);
    assert.deepEqual(lines, [
      { kind: "hunk", hunk: 1, text: "@@ -10,3 +10,4 @@ fn main() {" },
      {
        kind: "context",
        hunk: 1,
        text: "let a = 1;",
        oldLine: 10,
        newLine: 10,
      },
      { kind: "delete", hunk: 1, text: "let b = 2;", oldLine: 11 },
      { kind: "add", hunk: 1, text: "let b = 3;", newLine: 11 },
      { kind: "add", hunk: 1, text: "let c = 4;", newLine: 12 },
    ]);
  });
});

describe("normalizePr", () => {
  it("uses GraphQL node id and aggregates latest non-comment reviews and threads", () => {
    const item = {
      instance: "github.com",
      label: "GitHub",
      data: {
        id: "PR_kwDO123",
        number: 42,
        title: "Add worker thread",
        body: "Details",
        url: "https://github.com/org/repo/pull/42",
        createdAt: "2026-12-01T00:00:00Z",
        updatedAt: "2026-12-02T00:00:00Z",
        isDraft: false,
        mergeable: "CONFLICTING",
        mergeStateStatus: "DIRTY",
        reviewDecision: "CHANGES_REQUESTED",
        additions: 10,
        deletions: 2,
        changedFiles: 3,
        headRefName: "feat/worker",
        baseRefName: "main",
        author: { login: "alice" },
        repository: { nameWithOwner: "org/repo", autoMergeAllowed: true },
        commits: {
          totalCount: 2,
          nodes: [
            { commit: { oid: "abc", statusCheckRollup: { state: "PENDING" } } },
          ],
        },
        reviews: {
          nodes: [
            { state: "CHANGES_REQUESTED", author: { login: "bob" } },
            { state: "APPROVED", author: { login: "bob" } },
            { state: "COMMENTED", author: { login: "bob" } },
            { state: "CHANGES_REQUESTED", author: { login: "carol" } },
          ],
        },
        reviewThreads: {
          nodes: [
            { isResolved: false, comments: { totalCount: 2 } },
            { isResolved: true, comments: { totalCount: 1 } },
          ],
        },
        autoMergeRequest: null,
        mergeQueueEntry: null,
        labels: { nodes: [{ name: "bug" }] },
        comments: { totalCount: 4 },
      },
    };

    const pr = normalizePr(item, "github.com", "GitHub");
    assert.equal(pr.id, "PR_kwDO123");
    assert.equal(pr.number, 42);
    assert.equal(pr.ciStatus, "pending");
    assert.equal(pr.mergeable, false);
    assert.deepEqual(pr.reviews, {
      approved: ["bob"],
      changesRequested: ["carol"],
    });
    assert.equal(pr.unresolvedThreadCount, 1);
    assert.equal(pr.commentCount, 7);
    assert.deepEqual(pr.labels, ["bug"]);
  });
});

describe("buildThreads", () => {
  it("groups replies under their root comment and flattens nested chains", () => {
    const comments = [
      {
        id: 1,
        author: "a",
        body: "root",
        createdAt: "2026-12-01T00:00:00Z",
        path: "src/a.ts",
        line: 5,
        inReplyToId: null,
      },
      {
        id: 2,
        author: "b",
        body: "reply 1",
        createdAt: "2026-12-01T01:00:00Z",
        path: "src/a.ts",
        line: 5,
        inReplyToId: 1,
      },
      {
        id: 3,
        author: "a",
        body: "reply 2",
        createdAt: "2026-12-01T02:00:00Z",
        path: "src/a.ts",
        line: 5,
        inReplyToId: 2,
      },
      {
        id: 4,
        author: "c",
        body: "standalone",
        createdAt: "2026-12-01T03:00:00Z",
        path: null,
        line: null,
        inReplyToId: null,
      },
    ];

    const threads = buildThreads(comments);
    assert.equal(threads.length, 2);
    assert.equal(threads[0].root.id, 1);
    assert.deepEqual(
      threads[0].replies.map((r) => r.id),
      [2, 3],
    );
    assert.equal(threads[1].root.id, 4);
    assert.deepEqual(threads[1].replies, []);
  });
});

describe("truncateMiddle", () => {
  it("leaves short strings untouched and truncates long strings around the middle", () => {
    assert.equal(truncateMiddle("short", 10), "short");
    const out = truncateMiddle("feature/very-long-branch-name", 13);
    assert.equal(out, "featu...-name");
    assert.equal(out.length, 13);
  });
});
