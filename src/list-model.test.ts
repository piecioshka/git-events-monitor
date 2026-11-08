import { describe, expect, it } from "vitest";
import {
  listState,
  matchesFilter,
  canPull,
  canPush,
  hasProblem,
  isOutOfSync,
  parseRepoSort,
  repoStatusKind,
  sortRepos,
  type RepoSort,
} from "./list-model";
import type { AccessError, RepoStatus, Snapshot } from "./api";

function repo(overrides: Partial<RepoStatus>): RepoStatus {
  return {
    path: "/w/a",
    name: "a",
    workspace: "/w",
    relativePath: "a",
    remoteUrl: "git@example.com:a.git",
    hasRemote: true,
    latestRemote: null,
    localHead: null,
    isPrivate: false,
    webUrl: null,
    sshKey: null,
    untrackedFiles: 0,
    unpushedCommits: 0,
    lastFetchAt: null,
    error: null,
    events: [],
    ...overrides,
  };
}

function commitAt(timestamp: number): RepoStatus["latestRemote"] {
  return {
    sha: "abc",
    branch: "origin/main",
    author: "x",
    subject: "y",
    timestamp,
  };
}

function snapshot(overrides: Partial<Snapshot>): Snapshot {
  return { repos: [], lastCheckAt: null, checking: false, ...overrides };
}

describe("sortRepos", () => {
  it("defaults to newest remote commit, then name", () => {
    const sorted = sortRepos([
      repo({ name: "old", latestRemote: commitAt(10) }),
      repo({ name: "none", hasRemote: false }),
      repo({
        name: "broken",
        error: { kind: "vpn", message: "timeout", host: null },
      }),
      repo({ name: "new", latestRemote: commitAt(20) }),
      repo({ name: "also-none", hasRemote: false }),
    ]);
    expect(sorted.map((r) => r.name)).toEqual([
      "new",
      "old",
      "also-none",
      "broken",
      "none",
    ]);
  });
});

describe("matchesFilter", () => {
  it("matches name or relative path, case-insensitive", () => {
    const r = repo({
      name: "platform-core",
      relativePath: "clients/acme/platform-core",
    });
    expect(matchesFilter(r, "")).toBe(true);
    expect(matchesFilter(r, "PLATFORM")).toBe(true);
    expect(matchesFilter(r, "acme")).toBe(true);
    expect(matchesFilter(r, "  acme  ")).toBe(true);
    expect(matchesFilter(r, "payments")).toBe(false);
  });
});

describe("repoStatusKind", () => {
  it("shows the error even for a repo without a remote", () => {
    expect(
      repoStatusKind(
        repo({
          hasRemote: false,
          error: { kind: "other", message: "boom", host: null },
        }),
      ),
    ).toBe("error");
    expect(repoStatusKind(repo({ hasRemote: false }))).toBe("noRemote");
    expect(repoStatusKind(repo({}))).toBe("ok");
  });
});

describe("listState", () => {
  const ws = ["/w"];

  it("asks for a workspace when none is configured", () => {
    expect(listState([], snapshot({ repos: [repo({})] }), 1)).toBe(
      "noWorkspaces",
    );
  });

  it("shows checking before the first check finishes", () => {
    expect(listState(ws, snapshot({}), 0)).toBe("checking");
    expect(listState(ws, snapshot({ checking: true }), 0)).toBe("checking");
    expect(listState(ws, snapshot({ checking: true, lastCheckAt: 5 }), 0)).toBe(
      "checking",
    );
  });

  it("reports no repositories after a finished check", () => {
    expect(listState(ws, snapshot({ lastCheckAt: 5 }), 0)).toBe("noRepos");
  });

  it("reports no matches when the filter hides everything", () => {
    expect(
      listState(ws, snapshot({ repos: [repo({})], lastCheckAt: 5 }), 0),
    ).toBe("noMatches");
  });

  it("shows the list otherwise", () => {
    expect(
      listState(
        ws,
        snapshot({ repos: [repo({})], lastCheckAt: 5, checking: true }),
        1,
      ),
    ).toBe("list");
  });
});

describe("sortRepos modes", () => {
  const behind = (count: number): RepoStatus["localHead"] => ({
    branch: "main",
    detached: false,
    upstream: "origin/main",
    ahead: 0,
    behind: count,
  });
  const broken = repo({
    name: "broken",
    latestRemote: commitAt(1),
    localHead: behind(1),
    error: { kind: "vpn", message: "x", host: null },
  });
  const fresh = repo({
    name: "fresh",
    latestRemote: commitAt(3),
    localHead: behind(0),
  });
  const stale = repo({
    name: "Stale",
    latestRemote: commitAt(2),
    localHead: behind(5),
  });
  const empty = repo({ name: "empty" });
  const names = (mode: RepoSort): string[] =>
    sortRepos([stale, empty, fresh, broken], mode).map((r) => r.name);

  it("orders by newest remote commit, ignoring errors", () => {
    expect(names("recent")).toEqual(["fresh", "Stale", "broken", "empty"]);
  });

  it("orders by name without regard to case", () => {
    expect(names("name")).toEqual(["broken", "empty", "fresh", "Stale"]);
  });

  it("orders by how many commits are waiting, then by name", () => {
    expect(names("behind")).toEqual(["Stale", "broken", "empty", "fresh"]);
  });

  it("falls back to newest commit for an unknown stored value", () => {
    expect(parseRepoSort("name")).toBe("name");
    expect(parseRepoSort("status")).toBe("recent");
    expect(parseRepoSort("bogus")).toBe("recent");
    expect(parseRepoSort(null)).toBe("recent");
  });
});

describe("canPull", () => {
  const head = {
    branch: "main",
    detached: false,
    upstream: "origin/main",
    ahead: 0,
    behind: 2,
  };

  it("allows a repository that can be fast-forwarded", () => {
    expect(canPull(repo({ name: "a", localHead: head }))).toBe(true);
  });

  it.each([
    ["nothing to pull", { ...head, behind: 0 }],
    ["diverged history", { ...head, ahead: 1 }],
    ["detached HEAD", { ...head, detached: true }],
    ["no upstream", { ...head, upstream: null }],
  ])("refuses %s", (_name, localHead) => {
    expect(canPull(repo({ name: "a", localHead }))).toBe(false);
  });

  it("refuses a repository without commits or with an access error", () => {
    expect(canPull(repo({ name: "a", localHead: null }))).toBe(false);
    expect(
      canPull(
        repo({
          name: "a",
          localHead: head,
          error: { kind: "vpn", message: "", host: null },
        }),
      ),
    ).toBe(false);
  });
});

describe("hasProblem", () => {
  it("is true only for a repository with an access error", () => {
    const error: AccessError = { kind: "vpn", message: "", host: null };
    expect(hasProblem(repo({ name: "a", error }))).toBe(true);
    expect(hasProblem(repo({ name: "a", hasRemote: false, error }))).toBe(true);
    expect(hasProblem(repo({ name: "a" }))).toBe(false);
    expect(hasProblem(repo({ name: "a", hasRemote: false }))).toBe(false);
  });
});

describe("isOutOfSync", () => {
  const head = {
    branch: "main",
    detached: false,
    upstream: "origin/main",
    ahead: 0,
    behind: 0,
  };

  it("is false for a repository that matches its remote", () => {
    expect(isOutOfSync(repo({ name: "a", localHead: head }))).toBe(false);
  });

  it.each([
    ["ahead", { localHead: { ...head, ahead: 1 } }],
    ["behind", { localHead: { ...head, behind: 1 } }],
    ["no upstream", { localHead: { ...head, upstream: null } }],
    [
      "detached HEAD",
      { localHead: { ...head, detached: true, upstream: null } },
    ],
    ["unpushed commits", { localHead: head, unpushedCommits: 1 }],
    ["untracked files", { localHead: head, untrackedFiles: 1 }],
  ])("is true with %s", (_name, partial) => {
    expect(isOutOfSync(repo({ name: "a", ...partial }))).toBe(true);
  });

  it("has nothing to compare without a remote", () => {
    const local = { hasRemote: false, untrackedFiles: 3 };
    expect(isOutOfSync(repo({ name: "a", ...local }))).toBe(false);
  });
});

describe("canPush", () => {
  const head = {
    branch: "main",
    detached: false,
    upstream: "origin/main",
    ahead: 2,
    behind: 0,
  };

  it("allows a repository with commits to send", () => {
    expect(canPush(repo({ name: "a", localHead: head }))).toBe(true);
  });

  it.each([
    ["nothing to send", { ...head, ahead: 0 }],
    ["diverged history", { ...head, behind: 1 }],
    ["detached HEAD", { ...head, detached: true }],
    ["no upstream", { ...head, upstream: null }],
  ])("refuses %s", (_name, localHead) => {
    expect(canPush(repo({ name: "a", localHead }))).toBe(false);
  });

  it("refuses a repository with an access error", () => {
    const error: AccessError = { kind: "vpn", message: "", host: null };
    expect(canPush(repo({ name: "a", localHead: head, error }))).toBe(false);
  });
});
