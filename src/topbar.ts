import appIconUrl from "../src-tauri/icons/source.svg";
import { el, iconButton } from "./dom";
import { t } from "./i18n";
import { icon } from "./icons";

export interface TopbarHandlers {
  checkNow(): void;
  goHome(): void;
  toggleEvents(): void;
  toggleSsh(): void;
  openSettings(): void;
}

export type TopbarView = "list" | "events" | "ssh" | "settings";

export interface Topbar {
  element: HTMLElement;
  setChecking(checking: boolean): void;
}

/** App icon, title and check now on the left; home, events, SSH keys and settings on the right; language and theme live in Settings. */
export function createTopbar(
  checking: boolean,
  activeView: TopbarView,
  handlers: TopbarHandlers,
): Topbar {
  const header = el("header", "topbar");
  const logo = document.createElement("img");
  logo.className = "topbar-logo";
  logo.src = appIconUrl;
  logo.alt = "";
  const title = el("h1", "topbar-title", t("appName"));

  const actions = el("div", "topbar-actions");
  const check = iconButton("check-button", t("checkNow"), icon("refresh"));
  check.addEventListener("click", handlers.checkNow);

  const home = iconButton("home-button", t("openHome"), icon("home"));
  home.setAttribute("aria-pressed", String(activeView === "list"));
  home.addEventListener("click", handlers.goHome);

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

  actions.append(home, events, ssh, settings);
  header.append(logo, title, check, actions);

  const setChecking = (value: boolean): void => {
    check.classList.toggle("is-spinning", value);
    check.setAttribute("aria-busy", String(value));
  };
  setChecking(checking);
  return { element: header, setChecking };
}
