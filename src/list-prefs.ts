import type { EventKind } from "./api";
import { parseHiddenKinds } from "./events-model";
import { parseRepoSort, type RepoSort } from "./list-model";

export type RepoViewMode = "list" | "tree";

const VIEW_KEY = "git-events-monitor:repoView";
const SORT_KEY = "git-events-monitor:repoSort";
const HIDDEN_KINDS_KEY = "git-events-monitor:hiddenEventKinds";

export function parseViewMode(value: string | null): RepoViewMode {
  return value === "tree" ? "tree" : "list";
}

// Storage can be unavailable; the preference then only lasts for this session.
export function readPreference(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function writePreference(key: string, value: string): void {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Keep working with the in-memory value.
  }
}

export function loadViewMode(): RepoViewMode {
  return parseViewMode(readPreference(VIEW_KEY));
}

export function saveViewMode(mode: RepoViewMode): void {
  writePreference(VIEW_KEY, mode);
}

export function loadRepoSort(): RepoSort {
  return parseRepoSort(readPreference(SORT_KEY));
}

export function saveRepoSort(mode: RepoSort): void {
  writePreference(SORT_KEY, mode);
}

export function loadHiddenKinds(): Set<EventKind> {
  return parseHiddenKinds(readPreference(HIDDEN_KINDS_KEY));
}

export function saveHiddenKinds(hidden: ReadonlySet<EventKind>): void {
  writePreference(HIDDEN_KINDS_KEY, JSON.stringify([...hidden]));
}
