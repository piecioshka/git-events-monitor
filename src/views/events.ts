import type { EventKind, Snapshot } from "../api";
import { el, iconButton } from "../dom";
import {
  aggregateEvents,
  groupByDay,
  hideKinds,
  presentKinds,
  type FeedItem,
} from "../events-model";
import { describeEvent, formatDateTime } from "../format";
import { t, type MessageKey } from "../i18n";
import { icon } from "../icons";
import { loadHiddenKinds, saveHiddenKinds } from "../list-prefs";

const kindLabels: Record<EventKind, MessageKey> = {
  newCommits: "kindNewCommits",
  forcePush: "kindForcePush",
  newBranch: "kindNewBranch",
  deletedBranch: "kindDeletedBranch",
  newTag: "kindNewTag",
  movedTag: "kindMovedTag",
  deletedTag: "kindDeletedTag",
  pullRequest: "kindPullRequest",
  pullRequestReview: "kindPullRequestReview",
  pullRequestReviewComment: "kindPullRequestReviewComment",
  issue: "kindIssue",
  issueComment: "kindIssueComment",
  commitComment: "kindCommitComment",
  release: "kindRelease",
  discussion: "kindDiscussion",
  discussionComment: "kindDiscussionComment",
  fork: "kindFork",
  star: "kindStar",
  member: "kindMember",
  public: "kindPublic",
  wiki: "kindWiki",
};

// Survives re-renders: the view is rebuilt after every check.
const hiddenKinds = loadHiddenKinds();

function feedItem({ repo, event }: FeedItem): HTMLElement {
  const item = el("li", `feed-item event-${event.kind}`);
  const head = el("div", "feed-item-head");
  const name = el("span", "feed-repo", repo.name);
  name.title = repo.relativePath;
  head.append(
    name,
    el("span", "event-date", formatDateTime(event.at).slice(11)),
  );
  item.append(head, el("div", "event-text", describeEvent(event)));
  return item;
}

function emptyBody(message: string): HTMLElement {
  const body = el("div", "list-body feed-body");
  const empty = el("div", "empty-state");
  empty.append(el("p", "empty-text", message));
  body.append(empty);
  return body;
}

function feedBody(items: readonly FeedItem[]): HTMLElement {
  if (items.length === 0) {
    return emptyBody(t("eventsEmpty"));
  }
  const days = groupByDay(hideKinds(items, hiddenKinds));
  if (days.length === 0) {
    return emptyBody(t("eventsNoMatches"));
  }
  const body = el("div", "list-body feed-body");
  for (const { day, items: dayItems } of days) {
    const section = el("section", "feed-day");
    const list = el("ul", "feed-list");
    list.append(...dayItems.map(feedItem));
    section.append(el("h3", "feed-day-title", day), list);
    body.append(section);
  }
  return body;
}

function kindFilter(
  items: readonly FeedItem[],
  onChange: () => void,
): HTMLElement {
  const group = el("div", "feed-filter");
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", t("eventsFilterLabel"));
  for (const kind of presentKinds(items)) {
    const chip = el("button", `feed-chip event-${kind}`);
    chip.type = "button";
    chip.setAttribute("aria-pressed", String(!hiddenKinds.has(kind)));
    chip.append(el("span", "feed-chip-dot"), t(kindLabels[kind]));
    chip.addEventListener("click", () => {
      if (hiddenKinds.has(kind)) {
        hiddenKinds.delete(kind);
      } else {
        hiddenKinds.add(kind);
      }
      saveHiddenKinds(hiddenKinds);
      chip.setAttribute("aria-pressed", String(!hiddenKinds.has(kind)));
      onChange();
    });
    group.append(chip);
  }
  return group;
}

export function createEventsView(
  snapshot: Snapshot,
  goBack: () => void,
): HTMLElement {
  const view = el("main", "view events-view");
  const header = el("div", "view-header");
  const back = iconButton("back-button", t("back"), icon("arrowLeft"));
  back.addEventListener("click", goBack);
  header.append(back, el("h2", "view-title", t("eventsTitle")));

  const items = aggregateEvents(snapshot.repos);
  let body = feedBody(items);
  view.append(header);
  if (items.length > 0) {
    view.append(
      kindFilter(items, () => {
        const next = feedBody(items);
        body.replaceWith(next);
        body = next;
      }),
    );
  }
  view.append(body);
  return view;
}
