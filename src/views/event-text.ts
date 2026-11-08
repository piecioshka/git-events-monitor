import type { RepoEvent } from "../api";
import { externalLink } from "../dom";
import { describeEvent } from "../format";

/** The event description, as a link when the event has a page. */
export function eventText(event: RepoEvent): Node | string {
  const text = describeEvent(event);
  return event.url === null
    ? text
    : externalLink("event-link", text, event.url);
}
