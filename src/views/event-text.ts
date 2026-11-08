import type { RepoEvent, RepoStatus } from "../api";
import { externalLink } from "../dom";
import { eventUrl } from "../events-model";
import { describeEvent } from "../format";

/** The event description, as a link when it is about commits on GitHub. */
export function eventText(repo: RepoStatus, event: RepoEvent): Node | string {
  const text = describeEvent(event);
  const url = eventUrl(repo, event);
  return url === null ? text : externalLink("event-link", text, url);
}
