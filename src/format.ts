import type {
  AccessError,
  AppInfo,
  LocalHead,
  RepoEvent,
  RepoStatus,
} from "./api";
import { getLanguage, polishPlural, t } from "./i18n";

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

function countPhrase(
  count: number,
  en: [string, string],
  pl: [string, string, string],
): string {
  if (getLanguage() === "pl") {
    return `${count} ${polishPlural(count, ...pl)}`;
  }
  return `${count} ${count === 1 ? en[0] : en[1]}`;
}

/** Work that exists only on this machine; empty when there is none. */
export function formatLocalChanges(
  repo: Pick<RepoStatus, "untrackedFiles" | "unpushedCommits">,
): string[] {
  const parts: string[] = [];
  if (repo.unpushedCommits > 0) {
    parts.push(
      countPhrase(
        repo.unpushedCommits,
        ["unpushed commit", "unpushed commits"],
        [
          "niewypchnięty commit",
          "niewypchnięte commity",
          "niewypchniętych commitów",
        ],
      ),
    );
  }
  if (repo.untrackedFiles > 0) {
    parts.push(
      countPhrase(
        repo.untrackedFiles,
        ["untracked file", "untracked files"],
        ["nieśledzony plik", "nieśledzone pliki", "nieśledzonych plików"],
      ),
    );
  }
  return parts;
}

function newCommitsEn(count: number | null, ref: string): string {
  if (count === null) {
    return `new commits on ${ref}`;
  }
  return count === 1
    ? `1 new commit on ${ref}`
    : `${count} new commits on ${ref}`;
}

function newCommitsPl(count: number | null, ref: string): string {
  if (count === null) {
    return `nowe commity na ${ref}`;
  }
  return `${count} ${polishPlural(count, "nowy commit", "nowe commity", "nowych commitów")} na ${ref}`;
}

// Same phrases as `diff::describe` in the Rust backend (notifications).
const phrases: Record<
  Exclude<RepoEvent["kind"], "newCommits">,
  { en: string; pl: string }
> = {
  forcePush: { en: "force push on", pl: "force push na" },
  newBranch: { en: "new branch", pl: "nowa gałąź" },
  deletedBranch: { en: "deleted branch", pl: "usunięta gałąź" },
  newTag: { en: "new tag", pl: "nowy tag" },
  deletedTag: { en: "deleted tag", pl: "usunięty tag" },
  movedTag: { en: "moved tag", pl: "przesunięty tag" },
};

export function describeEvent(event: RepoEvent): string {
  const lang = getLanguage();
  if (event.kind === "newCommits") {
    return lang === "pl"
      ? newCommitsPl(event.count, event.refName)
      : newCommitsEn(event.count, event.refName);
  }
  return `${phrases[event.kind][lang]} ${event.refName}`;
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

/** Unit text after the interval number: "minute(s)" / "minutę", "minuty", "minut". */
export function intervalUnit(minutes: number): string {
  if (getLanguage() === "pl") {
    return polishPlural(minutes, "minutę", "minuty", "minut");
  }
  return minutes === 1 ? "minute" : "minutes";
}
