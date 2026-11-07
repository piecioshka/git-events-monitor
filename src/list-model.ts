import type { RepoStatus, Snapshot } from "./api";

export type RepoStatusKind = "ok" | "error" | "noRemote";

/** An error wins over "no remote": internal errors also happen in repos without a remote. */
export function repoStatusKind(repo: RepoStatus): RepoStatusKind {
  if (repo.error !== null) {
    return "error";
  }
  return repo.hasRemote ? "ok" : "noRemote";
}

/** Errors first, then by newest remote commit, then by name. */
export function sortRepos(repos: readonly RepoStatus[]): RepoStatus[] {
  return [...repos].sort((a, b) => {
    const errorOrder = Number(b.error !== null) - Number(a.error !== null);
    if (errorOrder !== 0) {
      return errorOrder;
    }
    const timeOrder =
      (b.latestRemote?.timestamp ?? -Infinity) -
      (a.latestRemote?.timestamp ?? -Infinity);
    if (timeOrder !== 0 && !Number.isNaN(timeOrder)) {
      return timeOrder;
    }
    return a.name.localeCompare(b.name);
  });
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
