import type { RepoStatus, Snapshot } from "./api";
import type { RepoCompare } from "./tree-model";

export type RepoStatusKind = "ok" | "error" | "noRemote";

/** An error wins over "no remote": internal errors also happen in repos without a remote. */
export function repoStatusKind(repo: RepoStatus): RepoStatusKind {
  if (repo.error !== null) {
    return "error";
  }
  return repo.hasRemote ? "ok" : "noRemote";
}

export function hasProblem(repo: RepoStatus): boolean {
  return repoStatusKind(repo) === "error";
}

/** Anything that keeps a repository from matching its remote exactly. */
export function isOutOfSync(repo: RepoStatus): boolean {
  if (!repo.hasRemote) {
    return false;
  }
  const head = repo.localHead;
  const headDiffers =
    head !== null &&
    (head.ahead > 0 || head.behind > 0 || head.upstream === null);
  return headDiffers || repo.unpushedCommits > 0 || repo.untrackedFiles > 0;
}

/** A fast-forward is possible: behind the upstream and nothing local on top. */
export function canPull(repo: RepoStatus): boolean {
  const head = repo.localHead;
  return (
    repo.error === null &&
    head !== null &&
    !head.detached &&
    head.upstream !== null &&
    head.ahead === 0 &&
    head.behind > 0
  );
}

/** A plain push works: ahead of the upstream and nothing to fetch first. */
export function canPush(repo: RepoStatus): boolean {
  const head = repo.localHead;
  return (
    repo.error === null &&
    head !== null &&
    !head.detached &&
    head.upstream !== null &&
    head.ahead > 0 &&
    head.behind === 0
  );
}

export const REPO_SORTS = ["recent", "name", "behind"] as const;

export type RepoSort = (typeof REPO_SORTS)[number];

export function parseRepoSort(value: string | null): RepoSort {
  return REPO_SORTS.find((mode) => mode === value) ?? "recent";
}

function byName(a: RepoStatus, b: RepoStatus): number {
  return a.name.localeCompare(b.name);
}

function byNewestCommit(a: RepoStatus, b: RepoStatus): number {
  const order =
    (b.latestRemote?.timestamp ?? -Infinity) -
    (a.latestRemote?.timestamp ?? -Infinity);
  return order !== 0 && !Number.isNaN(order) ? order : byName(a, b);
}

const comparators: Record<RepoSort, RepoCompare> = {
  recent: byNewestCommit,
  name: byName,
  behind: (a, b) =>
    (b.localHead?.behind ?? 0) - (a.localHead?.behind ?? 0) || byName(a, b),
};

export function repoComparator(mode: RepoSort): RepoCompare {
  return comparators[mode];
}

export function sortRepos(
  repos: readonly RepoStatus[],
  mode: RepoSort = "recent",
): RepoStatus[] {
  return [...repos].sort(comparators[mode]);
}

export function matchesFilter(repo: RepoStatus, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (needle === "") {
    return true;
  }
  return (
    repo.name.toLowerCase().includes(needle) ||
    repo.relativePath.toLowerCase().includes(needle)
  );
}

export type ListState =
  "noWorkspaces" | "checking" | "noRepos" | "noMatches" | "list";

export function listState(
  workspaces: readonly string[],
  snapshot: Snapshot,
  visibleCount: number,
): ListState {
  if (workspaces.length === 0) {
    return "noWorkspaces";
  }
  if (snapshot.repos.length === 0) {
    return snapshot.checking || snapshot.lastCheckAt === null
      ? "checking"
      : "noRepos";
  }
  return visibleCount === 0 ? "noMatches" : "list";
}
