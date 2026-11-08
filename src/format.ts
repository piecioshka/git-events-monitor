import type {
  AccessError,
  AppInfo,
  LocalHead,
  RepoEvent,
  RepoStatus,
  Snapshot,
} from "./api";
import { t } from "./i18n";

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

/** Unix seconds -> `YYYY-MM-DD HH:mm` in local time. */
export function formatDateTime(unixSecs: number): string {
  const d = new Date(unixSecs * 1000);
  const date = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  return `${date} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function formatBuild(info: AppInfo): string {
  if (info.commitTimestamp === null) {
    return info.commit;
  }
  return `${info.commit} (${formatDateTime(info.commitTimestamp)})`;
}

export interface LastCheckParts {
  /** Empty while there is no date to introduce. */
  prefix: string;
  value: string;
}

/** A running check is shown by the spinning refresh icon, not by this text. */
export function lastCheckParts(
  snapshot: Pick<Snapshot, "checking" | "lastCheckAt">,
): LastCheckParts {
  if (snapshot.lastCheckAt === null) {
    return { prefix: "", value: snapshot.checking ? "" : t("lastCheckNever") };
  }
  return {
    prefix: t("lastCheckPrefix"),
    value: formatDateTime(snapshot.lastCheckAt),
  };
}

export function formatAheadBehind(head: LocalHead): string {
  if (head.detached) {
    return t("detachedHead");
  }
  if (head.upstream === null) {
    return t("noUpstream");
  }
  if (head.ahead === 0 && head.behind === 0) {
    return t("inSync");
  }
  const parts: string[] = [];
  if (head.ahead > 0) {
    parts.push(`↑${head.ahead}`);
  }
  if (head.behind > 0) {
    parts.push(`↓${head.behind}`);
  }
  return parts.join(" ");
}

function countPhrase(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** Work that exists only on this machine; empty when there is none. */
export function formatLocalChanges(
  repo: Pick<RepoStatus, "untrackedFiles" | "unpushedCommits">,
): string[] {
  const parts: string[] = [];
  if (repo.unpushedCommits > 0) {
    parts.push(
      countPhrase(repo.unpushedCommits, "unpushed commit", "unpushed commits"),
    );
  }
  if (repo.untrackedFiles > 0) {
    parts.push(
      countPhrase(repo.untrackedFiles, "untracked file", "untracked files"),
    );
  }
  return parts;
}

function newCommits(count: number | null, ref: string): string {
  if (count === null) {
    return `new commits on ${ref}`;
  }
  return `${countPhrase(count, "new commit", "new commits")} on ${ref}`;
}

// Same phrases as `diff::describe` in the Rust backend (notifications).
const phrases: Record<Exclude<RepoEvent["kind"], "newCommits">, string> = {
  forcePush: "force push on",
  newBranch: "new branch",
  deletedBranch: "deleted branch",
  newTag: "new tag",
  deletedTag: "deleted tag",
  movedTag: "moved tag",
};

export function describeEvent(event: RepoEvent): string {
  if (event.kind === "newCommits") {
    return newCommits(event.count, event.refName);
  }
  return `${phrases[event.kind]} ${event.refName}`;
}

/** Short error text for the list; names the host when the backend knows it. */
export function errorLabel(error: Pick<AccessError, "kind" | "host">): string {
  const host = error.host;
  switch (error.kind) {
    case "vpn":
      return host === null ? t("errorVpn") : t("errorVpnHost", { host });
    case "sshKey":
      return host === null ? t("errorSshKey") : t("errorSshKeyHost", { host });
    case "other":
      return t("errorOther");
  }
}

/** Unit text after the interval number. */
export function intervalUnit(minutes: number): string {
  return minutes === 1 ? "minute" : "minutes";
}
