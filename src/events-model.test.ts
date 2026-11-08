import { describe, expect, it } from "vitest";
import type { EventKind, RepoEvent, RepoStatus } from "./api";
import {
  aggregateEvents,
  eventUrl,
  groupByDay,
  hideKinds,
  parseHiddenKinds,
} from "./events-model";

function event(at: number, refName = "origin/main"): RepoEvent {
  return {
    kind: "newCommits",
    refName,
    count: 1,
    at,
    sha: null,
    baseSha: null,
  };
}

function repo(name: string, events: RepoEvent[]): RepoStatus {
  return {
    path: `/w/${name}`,
    name,
    workspace: "/w",
    relativePath: name,
    remoteUrl: null,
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
    events,
  };
}

const DAY = 86400;

describe("aggregateEvents", () => {
  it("merges events of all repositories, newest first", () => {
    const merged = aggregateEvents([
      repo("a", [event(30), event(10)]),
      repo("b", [event(20)]),
    ]);
    expect(merged.map((item) => [item.repo.name, item.event.at])).toEqual([
      ["a", 30],
      ["b", 20],
      ["a", 10],
    ]);
  });

  it("orders events from the same moment by repository name", () => {
    const merged = aggregateEvents([
      repo("zeta", [event(5)]),
      repo("alpha", [event(5)]),
    ]);
    expect(merged.map((item) => item.repo.name)).toEqual(["alpha", "zeta"]);
  });

  it("returns nothing when no repository has events", () => {
    expect(aggregateEvents([repo("a", [])])).toEqual([]);
  });
});

describe("groupByDay", () => {
  it("splits events into days, keeping their order", () => {
    const merged = aggregateEvents([
      repo("a", [event(DAY + 7200), event(DAY + 3600), event(3600)]),
    ]);
    expect(
      groupByDay(merged).map((group) => [group.day, group.items.length]),
    ).toEqual([
      ["1970-01-02", 2],
      ["1970-01-01", 1],
    ]);
  });
});

describe("hideKinds", () => {
  const items = aggregateEvents([
    repo("a", [event(2), { ...event(1), kind: "forcePush" }]),
  ]);

  it("keeps everything when no kind is hidden", () => {
    expect(hideKinds(items, new Set())).toHaveLength(2);
  });

  it("drops events of the hidden kinds", () => {
    const visible = hideKinds(items, new Set<EventKind>(["newCommits"]));
    expect(visible.map((item) => item.event.kind)).toEqual(["forcePush"]);
  });
});

describe("parseHiddenKinds", () => {
  it("reads the stored kinds", () => {
    expect([...parseHiddenKinds('["newTag","forcePush"]')].sort()).toEqual([
      "forcePush",
      "newTag",
    ]);
  });

  it("ignores unknown kinds", () => {
    expect([...parseHiddenKinds('["newTag","bogus",7]')]).toEqual(["newTag"]);
  });

  it("treats missing or broken values as nothing hidden", () => {
    expect(parseHiddenKinds(null).size).toBe(0);
    expect(parseHiddenKinds("not json").size).toBe(0);
    expect(parseHiddenKinds('{"a":1}').size).toBe(0);
  });
});

describe("eventUrl", () => {
  const github = { webUrl: "https://github.com/a/b" };
  const commits = (count: number | null): RepoEvent => ({
    kind: "newCommits",
    refName: "origin/main",
    count,
    at: 0,
    sha: "new",
    baseSha: "old",
  });

  it("opens the commit when there is one", () => {
    expect(eventUrl(github, commits(1))).toBe(
      "https://github.com/a/b/commit/new",
    );
  });

  it("opens the comparison when there are several", () => {
    expect(eventUrl(github, commits(3))).toBe(
      "https://github.com/a/b/compare/old...new",
    );
  });

  it("opens the new head when the count is unknown or history was rewritten", () => {
    expect(eventUrl(github, commits(null))).toBe(
      "https://github.com/a/b/commit/new",
    );
    expect(eventUrl(github, { ...commits(3), kind: "forcePush" })).toBe(
      "https://github.com/a/b/commit/new",
    );
  });

  it("has no link without a known host or commit", () => {
    expect(eventUrl({ webUrl: null }, commits(1))).toBeNull();
    expect(eventUrl(github, { ...commits(1), sha: null })).toBeNull();
  });
});
