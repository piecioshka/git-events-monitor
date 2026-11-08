import type { RepoEvent, RepoStatus } from "./api";
import { formatDateTime } from "./format";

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
