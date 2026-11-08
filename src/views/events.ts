import type { Snapshot } from "../api";
import { el, iconButton } from "../dom";
import { aggregateEvents, groupByDay, type FeedItem } from "../events-model";
import { describeEvent, formatDateTime } from "../format";
import { t } from "../i18n";
import { icon } from "../icons";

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

function feedBody(snapshot: Snapshot): HTMLElement {
  const body = el("div", "list-body feed-body");
  const days = groupByDay(aggregateEvents(snapshot.repos));
  if (days.length === 0) {
    const empty = el("div", "empty-state");
    empty.append(el("p", "empty-text", t("eventsEmpty")));
    body.append(empty);
    return body;
  }
  for (const { day, items } of days) {
    const section = el("section", "feed-day");
    const list = el("ul", "feed-list");
    list.append(...items.map(feedItem));
    section.append(el("h3", "feed-day-title", day), list);
    body.append(section);
  }
  return body;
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
  view.append(header, feedBody(snapshot));
  return view;
}
