import { el, iconButton } from "./dom";
import { t } from "./i18n";
import { icon } from "./icons";

export interface TopbarHandlers {
  checkNow(): void;
  toggleEvents(): void;
  toggleSsh(): void;
  openSettings(): void;
}

export type TopbarView = "events" | "ssh" | "settings" | null;

export interface Topbar {
  element: HTMLElement;
  setChecking(checking: boolean): void;
}

/** Title, check now, events, SSH keys and settings; language and theme live in Settings. */
export function createTopbar(
  checking: boolean,
  activeView: TopbarView,
  handlers: TopbarHandlers,
): Topbar {
  const header = el("header", "topbar");
  const title = el("h1", "topbar-title", t("appName"));

  const actions = el("div", "topbar-actions");
  const check = iconButton("check-button", t("checkNow"), icon("refresh"));
  check.addEventListener("click", handlers.checkNow);

  const events = iconButton("events-button", t("eventsTitle"), icon("bell"));
  events.setAttribute("aria-pressed", String(activeView === "events"));
  events.addEventListener("click", handlers.toggleEvents);

  const ssh = iconButton("ssh-button", t("sshTitle"), icon("key"));
  ssh.setAttribute("aria-pressed", String(activeView === "ssh"));
  ssh.addEventListener("click", handlers.toggleSsh);

  const settings = iconButton(
    "settings-button",
    t("openSettings"),
    icon("settings"),
  );
  settings.setAttribute("aria-pressed", String(activeView === "settings"));
  settings.addEventListener("click", handlers.openSettings);

  actions.append(check, events, ssh, settings);
  header.append(title, actions);

  const setChecking = (value: boolean): void => {
    check.classList.toggle("is-spinning", value);
    check.setAttribute("aria-busy", String(value));
  };
  setChecking(checking);
  return { element: header, setChecking };
}
