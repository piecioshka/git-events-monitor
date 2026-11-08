import type { EventKind, Snapshot } from "../api";
import { el, emptyState, toggleMember } from "../dom";
import {
  aggregateEvents,
  EVENT_KINDS,
  groupByDay,
  hideKinds,
  type FeedItem,
} from "../events-model";
import { formatDateTime } from "../format";
import { t, type MessageKey } from "../i18n";
import { icon } from "../icons";
import { eventText } from "./event-text";
import { viewHeader } from "./header";
import { loadHiddenKinds, saveHiddenKinds } from "../list-prefs";

const kindLabels: Record<EventKind, MessageKey> = {
  newCommits: "kindNewCommits",
  forcePush: "kindForcePush",
  newBranch: "kindNewBranch",
  deletedBranch: "kindDeletedBranch",
  newTag: "kindNewTag",
  movedTag: "kindMovedTag",
  deletedTag: "kindDeletedTag",
};

// Survives re-renders: the view is rebuilt after every check.
const hiddenKinds = loadHiddenKinds();
const collapsedDays = new Set<string>();

function feedItem({ repo, event }: FeedItem): HTMLElement {
  const item = el("li", `feed-item event-${event.kind}`);
  const head = el("div", "feed-item-head");
  const name = el("span", "feed-repo", repo.name);
  name.title = repo.relativePath;
  head.append(
    name,
    el("span", "event-date", formatDateTime(event.at).slice(11)),
  );
  const text = el("div", "event-text");
  text.append(eventText(repo, event));
  item.append(head, text);
  return item;
}

function emptyBody(message: string): HTMLElement {
  const body = el("div", "list-body feed-body");
  body.append(emptyState(message));
  return body;
}

function daySection(day: string, items: readonly FeedItem[]): HTMLElement {
  const section = el("section", "feed-day");
  const list = el("ul", "feed-list");
  list.append(...items.map(feedItem));

  const toggle = el("button", "feed-day-title");
  toggle.type = "button";
  toggle.append(
    icon("chevronRight"),
    el("span", "feed-day-date", day),
    el("span", "feed-day-count", String(items.length)),
  );
  const sync = (): void => {
    const isOpen = !collapsedDays.has(day);
    section.classList.toggle("is-open", isOpen);
    toggle.setAttribute("aria-expanded", String(isOpen));
    list.hidden = !isOpen;
  };
  toggle.addEventListener("click", () => {
    toggleMember(collapsedDays, day);
    sync();
  });
  sync();

  const heading = el("h3", "feed-day-heading");
  heading.append(toggle);
  section.append(heading, list);
  return section;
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
  body.append(
    ...days.map(({ day, items: dayItems }) => daySection(day, dayItems)),
  );
  return body;
}

function kindFilter(onChange: () => void): HTMLElement {
  const group = el("div", "feed-filter");
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", t("eventsFilterLabel"));
  for (const kind of EVENT_KINDS) {
    const chip = el("button", `feed-chip event-${kind}`);
    chip.type = "button";
    chip.setAttribute("aria-pressed", String(!hiddenKinds.has(kind)));
    chip.append(el("span", "feed-chip-dot"), t(kindLabels[kind]));
    chip.addEventListener("click", () => {
      toggleMember(hiddenKinds, kind);
      saveHiddenKinds(hiddenKinds);
      chip.setAttribute("aria-pressed", String(!hiddenKinds.has(kind)));
      onChange();
    });
    group.append(chip);
  }
  return group;
}

export function createEventsView(snapshot: Snapshot): HTMLElement {
  const view = el("main", "view events-view");
  const items = aggregateEvents(snapshot.repos);
  let body = feedBody(items);
  view.append(viewHeader(t("eventsTitle")));
  if (items.length > 0) {
    view.append(
      kindFilter(() => {
        const next = feedBody(items);
        body.replaceWith(next);
        body = next;
      }),
    );
  }
  view.append(body);
  return view;
}
