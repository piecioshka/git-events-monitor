import { el } from "./dom";
import { t, type MessageKey } from "./i18n";

export type Tab = "repos" | "ssh";

const tabs: ReadonlyArray<{ id: Tab; label: MessageKey }> = [
  { id: "repos", label: "tabRepos" },
  { id: "ssh", label: "tabSsh" },
];

/** Tab bar under the topbar; tabs are buttons with `role="tab"`. */
export function createTabs(
  active: Tab,
  select: (tab: Tab) => void,
): HTMLElement {
  const bar = el("nav", "tabs");
  bar.setAttribute("role", "tablist");
  bar.setAttribute("aria-label", t("tabsLabel"));
  for (const tab of tabs) {
    const button = el("button", "tab", t(tab.label));
    button.type = "button";
    button.setAttribute("role", "tab");
    button.setAttribute("aria-selected", String(tab.id === active));
    button.addEventListener("click", () => select(tab.id));
    bar.append(button);
  }
  return bar;
}
