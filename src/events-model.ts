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
  "pullRequest",
  "pullRequestReview",
  "pullRequestReviewComment",
  "issue",
  "issueComment",
  "commitComment",
  "release",
  "discussion",
  "discussionComment",
  "fork",
  "star",
  "member",
  "public",
  "wiki",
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

/** Kinds that occur in the feed, in filter order. */
export function presentKinds(items: readonly FeedItem[]): EventKind[] {
  const present = new Set(items.map((item) => item.event.kind));
  return EVENT_KINDS.filter((kind) => present.has(kind));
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
