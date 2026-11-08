import type {
  AccessError,
  AppInfo,
  GithubEventKind,
  GitEventKind,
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
  Exclude<GitEventKind, "newCommits">,
  { en: string; pl: string }
> = {
  forcePush: { en: "force push on", pl: "force push na" },
  newBranch: { en: "new branch", pl: "nowa gałąź" },
  deletedBranch: { en: "deleted branch", pl: "usunięta gałąź" },
  newTag: { en: "new tag", pl: "nowy tag" },
  deletedTag: { en: "deleted tag", pl: "usunięty tag" },
  movedTag: { en: "moved tag", pl: "przesunięty tag" },
};

const actionVerbs = new Map<string, { en: string; pl: string }>([
  ["opened", { en: "opened", pl: "otwarto" }],
  ["closed", { en: "closed", pl: "zamknięto" }],
  ["reopened", { en: "reopened", pl: "ponownie otwarto" }],
  ["merged", { en: "merged", pl: "scalono" }],
  ["edited", { en: "edited", pl: "edytowano" }],
  ["created", { en: "created", pl: "utworzono" }],
  ["deleted", { en: "deleted", pl: "usunięto" }],
  ["published", { en: "published", pl: "opublikowano" }],
  ["released", { en: "released", pl: "wydano" }],
  ["prereleased", { en: "pre-released", pl: "wydano wstępnie" }],
  ["assigned", { en: "assigned", pl: "przypisano" }],
  ["unassigned", { en: "unassigned", pl: "cofnięto przypisanie" }],
  ["labeled", { en: "labeled", pl: "oznaczono" }],
  ["unlabeled", { en: "unlabeled", pl: "zdjęto etykietę z" }],
  ["answered", { en: "answered", pl: "odpowiedziano w" }],
  ["approved", { en: "approved", pl: "zatwierdzono" }],
  [
    "changes_requested",
    { en: "requested changes on", pl: "poproszono o zmiany w" },
  ],
  ["commented", { en: "reviewed", pl: "skomentowano" }],
]);

// `{verb}` is the translated GitHub action. Polish uses the impersonal past
// tense, which has no gender to get wrong for a login.
const githubPhrases: Record<GithubEventKind, { en: string; pl: string }> = {
  pullRequest: { en: "{verb} pull request", pl: "{verb} pull request" },
  pullRequestReview: { en: "{verb} pull request", pl: "{verb} pull request" },
  pullRequestReviewComment: {
    en: "commented on the code of pull request",
    pl: "skomentowano kod w pull request",
  },
  issue: { en: "{verb} issue", pl: "{verb} issue" },
  issueComment: { en: "commented on", pl: "skomentowano" },
  commitComment: { en: "commented on commit", pl: "skomentowano commit" },
  release: { en: "{verb} release", pl: "{verb} wydanie" },
  discussion: { en: "{verb} discussion", pl: "{verb} dyskusję" },
  discussionComment: {
    en: "commented on discussion",
    pl: "skomentowano dyskusję",
  },
  fork: { en: "forked to", pl: "utworzono forka" },
  star: { en: "starred the repository", pl: "dodano gwiazdkę" },
  member: { en: "added collaborator", pl: "dodano współpracownika" },
  public: {
    en: "made the repository public",
    pl: "upubliczniono repozytorium",
  },
  wiki: { en: "updated wiki", pl: "zaktualizowano wiki" },
};

function isGithubKind(kind: RepoEvent["kind"]): kind is GithubEventKind {
  return kind in githubPhrases;
}

function describeGithubEvent(
  event: RepoEvent,
  kind: GithubEventKind,
  lang: "en" | "pl",
): string {
  const action = event.action ?? "";
  const verb = actionVerbs.get(action)?.[lang] ?? action;
  const phrase = githubPhrases[kind][lang].replace("{verb}", () => verb);
  const text = `${phrase} ${event.refName}`.trim();
  if (event.actor === null) {
    return text;
  }
  return lang === "pl" ? `${event.actor}: ${text}` : `${event.actor} ${text}`;
}

export function describeEvent(event: RepoEvent): string {
  const lang = getLanguage();
  const kind = event.kind;
  if (isGithubKind(kind)) {
    return describeGithubEvent(event, kind, lang);
  }
  if (kind === "newCommits") {
    return lang === "pl"
      ? newCommitsPl(event.count, event.refName)
      : newCommitsEn(event.count, event.refName);
  }
  return `${phrases[kind][lang]} ${event.refName}`;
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
