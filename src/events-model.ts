import type { EventKind, RepoEvent, RepoStatus } from "./api";
import { formatDateTime } from "./format";

export const EVENT_KINDS: readonly EventKind[] = [
  "newCommits",
  "forcePush",
  "newBranch",
  "deletedBranch",
  "newTag",
  "movedTag",
  "deletedTag",
];

export interface FeedItem {
  repo: RepoStatus;
  event: RepoEvent;
}

export interface FeedDay {
  /** `YYYY-MM-DD` in local time. */
  day: string;
  items: FeedItem[];
}

/** Every event of every repository, newest first. */
export function aggregateEvents(repos: readonly RepoStatus[]): FeedItem[] {
  return repos
    .flatMap((repo) => repo.events.map((event) => ({ repo, event })))
    .sort(
      (a, b) =>
        b.event.at - a.event.at || a.repo.name.localeCompare(b.repo.name),
    );
}

export function groupByDay(items: readonly FeedItem[]): FeedDay[] {
  const days: FeedDay[] = [];
  for (const item of items) {
    const day = formatDateTime(item.event.at).slice(0, 10);
    const last = days[days.length - 1];
    if (last && last.day === day) {
      last.items.push(item);
    } else {
      days.push({ day, items: [item] });
    }
  }
  return days;
}

export function commitUrl(webUrl: string, sha: string): string {
  return `${webUrl}/commit/${sha}`;
}

/** One commit opens its page, several open the comparison of the whole range. */
export function eventUrl(
  repo: Pick<RepoStatus, "webUrl">,
  event: RepoEvent,
): string | null {
  if (repo.webUrl === null || event.sha === null) {
    return null;
  }
  const isRange =
    event.kind === "newCommits" &&
    event.count !== null &&
    event.count > 1 &&
    event.baseSha !== null;
  return isRange
    ? `${repo.webUrl}/compare/${event.baseSha}...${event.sha}`
    : commitUrl(repo.webUrl, event.sha);
}

export function hideKinds(
  items: readonly FeedItem[],
  hidden: ReadonlySet<EventKind>,
): FeedItem[] {
  return items.filter((item) => !hidden.has(item.event.kind));
}

export function parseHiddenKinds(value: string | null): Set<EventKind> {
  if (value === null) {
    return new Set();
  }
  try {
    const parsed: unknown = JSON.parse(value);
    const stored: unknown[] = Array.isArray(parsed) ? parsed : [];
    return new Set(EVENT_KINDS.filter((kind) => stored.includes(kind)));
  } catch {
    return new Set();
  }
}
