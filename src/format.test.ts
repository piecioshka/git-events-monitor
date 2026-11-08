import { beforeEach, describe, expect, it } from "vitest";
import {
  intervalUnit,
  describeEvent,
  errorLabel,
  formatAheadBehind,
  formatBuild,
  formatDateTime,
  formatLocalChanges,
} from "./format";
import { setLanguage } from "./i18n";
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
    actor: null,
    action: null,
  };
}

describe("formatDateTime", () => {
  it("formats unix seconds as local YYYY-MM-DD HH:mm", () => {
    expect(formatDateTime(0)).toBe("1970-01-01 00:00");
    expect(formatDateTime(1762525380)).toBe("2025-11-07 14:23");
  });
});

describe("formatAheadBehind", () => {
  beforeEach(() => setLanguage("en"));

  it("shows arrows when ahead or behind", () => {
    expect(formatAheadBehind(head({ ahead: 1, behind: 2 }))).toBe("↑1 ↓2");
    expect(formatAheadBehind(head({ ahead: 3 }))).toBe("↑3");
    expect(formatAheadBehind(head({ behind: 4 }))).toBe("↓4");
  });

  it("shows in sync", () => {
    expect(formatAheadBehind(head({}))).toBe("in sync");
    setLanguage("pl");
    expect(formatAheadBehind(head({}))).toBe("aktualne");
  });

  it("shows no upstream", () => {
    expect(formatAheadBehind(head({ upstream: null }))).toBe("no upstream");
    setLanguage("pl");
    expect(formatAheadBehind(head({ upstream: null }))).toBe("brak upstreamu");
  });

  it("shows detached HEAD", () => {
    expect(
      formatAheadBehind(head({ branch: null, detached: true, upstream: null })),
    ).toBe("detached HEAD");
  });
});

describe("describeEvent", () => {
  it("uses Polish plurals like the notifications", () => {
    setLanguage("pl");
    expect(describeEvent(commits(1))).toBe("1 nowy commit na origin/main");
    expect(describeEvent(commits(3))).toBe("3 nowe commity na origin/main");
    expect(describeEvent(commits(5))).toBe("5 nowych commitów na origin/main");
    expect(describeEvent(commits(12))).toBe(
      "12 nowych commitów na origin/main",
    );
    expect(describeEvent(commits(22))).toBe("22 nowe commity na origin/main");
    expect(describeEvent(commits(null))).toBe("nowe commity na origin/main");
  });

  it("uses English phrases like the notifications", () => {
    setLanguage("en");
    expect(describeEvent(commits(1))).toBe("1 new commit on origin/main");
    expect(describeEvent(commits(3))).toBe("3 new commits on origin/main");
    expect(describeEvent(commits(null))).toBe("new commits on origin/main");
    expect(
      describeEvent({
        kind: "forcePush",
        refName: "origin/dev",
        count: null,
        at: 0,
        actor: null,
        action: null,
      }),
    ).toBe("force push on origin/dev");
    expect(
      describeEvent({
        kind: "movedTag",
        refName: "v1.2",
        count: null,
        at: 0,
        actor: null,
        action: null,
      }),
    ).toBe("moved tag v1.2");
  });

  it("describes every kind in Polish", () => {
    setLanguage("pl");
    const ev = (kind: RepoEvent["kind"]): string =>
      describeEvent({
        kind,
        refName: "x",
        count: null,
        at: 0,
        actor: null,
        action: null,
      });
    expect(ev("forcePush")).toBe("force push na x");
    expect(ev("newBranch")).toBe("nowa gałąź x");
    expect(ev("deletedBranch")).toBe("usunięta gałąź x");
    expect(ev("newTag")).toBe("nowy tag x");
    expect(ev("deletedTag")).toBe("usunięty tag x");
    expect(ev("movedTag")).toBe("przesunięty tag x");
  });
});

describe("errorLabel", () => {
  const err = (kind: AccessErrorKind, host: string | null = null) => ({
    kind,
    message: "",
    host,
  });

  it("maps access error kinds without a host", () => {
    setLanguage("en");
    expect(errorLabel(err("vpn"))).toBe("No access - is VPN connected?");
    expect(errorLabel(err("sshKey"))).toBe("No access - missing SSH key");
    expect(errorLabel(err("other"))).toBe("Fetch failed");
    setLanguage("pl");
    expect(errorLabel(err("vpn"))).toBe(
      "Brak dostępu - czy VPN jest podłączony?",
    );
    expect(errorLabel(err("sshKey"))).toBe("Brak dostępu - brak klucza SSH");
    expect(errorLabel(err("other"))).toBe("Błąd pobierania");
  });

  it("names the unreachable host", () => {
    setLanguage("en");
    expect(errorLabel(err("vpn", "git.example.com"))).toBe(
      "No access to git.example.com - is VPN connected?",
    );
    expect(errorLabel(err("sshKey", "github.com-work"))).toBe(
      "No access to github.com-work - missing SSH key",
    );
    expect(errorLabel(err("other", "git.example.com"))).toBe("Fetch failed");
    setLanguage("pl");
    expect(errorLabel(err("vpn", "git.example.com"))).toBe(
      "Brak dostępu do git.example.com - czy VPN jest podłączony?",
    );
    expect(errorLabel(err("sshKey", "github.com-work"))).toBe(
      "Brak dostępu do github.com-work - brak klucza SSH",
    );
  });
});

describe("intervalUnit", () => {
  it("uses English singular and plural", () => {
    setLanguage("en");
    expect(intervalUnit(1)).toBe("minute");
    expect(intervalUnit(5)).toBe("minutes");
  });

  it("uses Polish forms matching the number", () => {
    setLanguage("pl");
    expect(intervalUnit(1)).toBe("minutę");
    expect(intervalUnit(2)).toBe("minuty");
    expect(intervalUnit(4)).toBe("minuty");
    expect(intervalUnit(5)).toBe("minut");
    expect(intervalUnit(12)).toBe("minut");
    expect(intervalUnit(22)).toBe("minuty");
    expect(intervalUnit(120)).toBe("minut");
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
    setLanguage("en");
    expect(
      formatLocalChanges({ unpushedCommits: 0, untrackedFiles: 0 }),
    ).toEqual([]);
  });

  it("names unpushed commits before untracked files", () => {
    setLanguage("en");
    expect(
      formatLocalChanges({ unpushedCommits: 1, untrackedFiles: 3 }),
    ).toEqual(["1 unpushed commit", "3 untracked files"]);
  });

  it("uses Polish plural forms", () => {
    setLanguage("pl");
    expect(
      formatLocalChanges({ unpushedCommits: 5, untrackedFiles: 2 }),
    ).toEqual(["5 niewypchniętych commitów", "2 nieśledzone pliki"]);
    expect(
      formatLocalChanges({ unpushedCommits: 1, untrackedFiles: 1 }),
    ).toEqual(["1 niewypchnięty commit", "1 nieśledzony plik"]);
  });
});

describe("describeEvent for GitHub events", () => {
  function github(
    kind: RepoEvent["kind"],
    refName: string,
    action: string | null,
  ): RepoEvent {
    return { kind, refName, count: null, at: 0, actor: "octocat", action };
  }

  it("translates the action and names the author", () => {
    setLanguage("en");
    expect(describeEvent(github("pullRequest", "#8 Fix", "merged"))).toBe(
      "octocat merged pull request #8 Fix",
    );
    setLanguage("pl");
    expect(describeEvent(github("issue", "#7", "closed"))).toBe(
      "octocat: zamknięto issue #7",
    );
  });

  it("maps a review state to its phrase", () => {
    setLanguage("en");
    expect(
      describeEvent(github("pullRequestReview", "#8", "changes_requested")),
    ).toBe("octocat requested changes on pull request #8");
  });

  it("falls back to the raw action GitHub adds later", () => {
    setLanguage("pl");
    expect(describeEvent(github("issue", "#7", "pinned"))).toBe(
      "octocat: pinned issue #7",
    );
  });

  it("has no dangling space for events without a target", () => {
    setLanguage("en");
    expect(describeEvent(github("star", "", "started"))).toBe(
      "octocat starred the repository",
    );
  });
});
