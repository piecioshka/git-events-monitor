import { el } from "../dom";

/** Title of a view opened from the topbar. */
export function viewHeader(title: string): HTMLElement {
  const header = el("div", "view-header");
  header.append(el("h2", "view-title", title));
  return header;
}
