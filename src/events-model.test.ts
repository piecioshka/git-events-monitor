import { describe, expect, it } from "vitest";
import type { RepoEvent, RepoStatus } from "./api";
import { aggregateEvents, groupByDay } from "./events-model";

function event(at: number, refName = "origin/main"): RepoEvent {
  return { kind: "newCommits", refName, count: 1, at };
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
