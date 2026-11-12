import { describe, expect, it } from "vitest";
import {
  intervalUnit,
  describeEvent,
  errorLabel,
  formatAheadBehind,
  formatBuild,
  formatVersion,
  formatDateTime,
  formatLocalChanges,
  lastCheckText,
} from "./format";
import type { AccessErrorKind, LocalHead, RepoEvent } from "./api";

function head(overrides: Partial<LocalHead>): LocalHead {
  return {
    branch: "main",
    detached: false,
    upstream: "origin/main",
    ahead: 0,
    behind: 0,
    ...overrides,
  };
}

function commits(count: number | null): RepoEvent {
  return {
    kind: "newCommits",
    refName: "origin/main",
    count,
    at: 0,
    url: null,
  };
}

describe("formatDateTime", () => {
  it("formats unix seconds as local YYYY-MM-DD HH:mm", () => {
    expect(formatDateTime(0)).toBe("1970-01-01 00:00");
    expect(formatDateTime(1762525380)).toBe("2025-11-07 14:23");
  });
});

describe("formatAheadBehind", () => {
  it("shows arrows when ahead or behind", () => {
    expect(formatAheadBehind(head({ ahead: 1, behind: 2 }))).toBe("↑1 ↓2");
    expect(formatAheadBehind(head({ ahead: 3 }))).toBe("↑3");
    expect(formatAheadBehind(head({ behind: 4 }))).toBe("↓4");
  });

  it("shows in sync", () => {
    expect(formatAheadBehind(head({}))).toBe("in sync");
  });

  it("shows no upstream", () => {
    expect(formatAheadBehind(head({ upstream: null }))).toBe("no upstream");
  });

  it("shows detached HEAD", () => {
    expect(
      formatAheadBehind(head({ branch: null, detached: true, upstream: null })),
    ).toBe("detached HEAD");
  });
});

describe("describeEvent", () => {
  it("uses English phrases like the notifications", () => {
    expect(describeEvent(commits(1))).toBe("1 new commit on origin/main");
    expect(describeEvent(commits(3))).toBe("3 new commits on origin/main");
    expect(describeEvent(commits(null))).toBe("new commits on origin/main");
    expect(
      describeEvent({
        kind: "forcePush",
        refName: "origin/dev",
        count: null,
        at: 0,
        url: null,
      }),
    ).toBe("force push on origin/dev");
    expect(
      describeEvent({
        kind: "movedTag",
        refName: "v1.2",
        count: null,
        at: 0,
        url: null,
      }),
    ).toBe("moved tag v1.2");
  });

  it("describes every kind", () => {
    const ev = (kind: RepoEvent["kind"]): string =>
      describeEvent({
        kind,
        refName: "x",
        count: null,
        at: 0,
        url: null,
      });
    expect(ev("forcePush")).toBe("force push on x");
    expect(ev("newBranch")).toBe("new branch x");
    expect(ev("deletedBranch")).toBe("deleted branch x");
    expect(ev("newTag")).toBe("new tag x");
    expect(ev("deletedTag")).toBe("deleted tag x");
    expect(ev("movedTag")).toBe("moved tag x");
  });
});

describe("errorLabel", () => {
  const err = (kind: AccessErrorKind, host: string | null = null) => ({
    kind,
    message: "",
    host,
  });

  it("maps access error kinds without a host", () => {
    expect(errorLabel(err("vpn"))).toBe("No access - is VPN connected?");
    expect(errorLabel(err("sshKey"))).toBe("No access - missing SSH key");
    expect(errorLabel(err("other"))).toBe("Fetch failed");
  });

  it("names the unreachable host", () => {
    expect(errorLabel(err("vpn", "git.example.com"))).toBe(
      "No access to git.example.com - is VPN connected?",
    );
    expect(errorLabel(err("sshKey", "github.com-work"))).toBe(
      "No access to github.com-work - missing SSH key",
    );
    expect(errorLabel(err("other", "git.example.com"))).toBe("Fetch failed");
  });
});

describe("intervalUnit", () => {
  it("uses English singular and plural", () => {
    expect(intervalUnit(1)).toBe("minute");
    expect(intervalUnit(5)).toBe("minutes");
  });
});

describe("formatVersion", () => {
  it("always adds the v prefix", () => {
    expect(formatVersion("0.1.0")).toBe("v0.1.0");
  });
});

describe("formatBuild", () => {
  it("shows the short commit with its date", () => {
    expect(
      formatBuild({ version: "0.1.0", commit: "a993a30", commitTimestamp: 0 }),
    ).toBe("a993a30 (1970-01-01 00:00)");
  });

  it("shows only the commit when its date is unknown", () => {
    expect(
      formatBuild({
        version: "0.1.0",
        commit: "unknown",
        commitTimestamp: null,
      }),
    ).toBe("unknown");
  });
});

describe("formatLocalChanges", () => {
  it("is empty when everything is pushed and tracked", () => {
    expect(
      formatLocalChanges({ unpushedCommits: 0, untrackedFiles: 0 }),
    ).toEqual([]);
  });

  it("names unpushed commits before untracked files", () => {
    expect(
      formatLocalChanges({ unpushedCommits: 1, untrackedFiles: 3 }),
    ).toEqual(["1 unpushed commit", "3 untracked files"]);
  });
});

describe("lastCheckText", () => {
  it("shows the date of the last check", () => {
    expect(lastCheckText({ checking: false, lastCheckAt: 0 })).toBe(
      "Last check: 1970-01-01 00:00",
    );
  });

  it("keeps the previous date during a check", () => {
    expect(lastCheckText({ checking: true, lastCheckAt: 0 })).toBe(
      "Last check: 1970-01-01 00:00",
    );
  });

  it("is empty during the very first check", () => {
    expect(lastCheckText({ checking: true, lastCheckAt: null })).toBe("");
  });

  it("says when nothing has been checked yet", () => {
    expect(lastCheckText({ checking: false, lastCheckAt: null })).toBe(
      "Not checked yet",
    );
  });
});
