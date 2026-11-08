import appIconUrl from "../src-tauri/icons/source.svg";
import { el, iconButton } from "./dom";
import type { LastCheckParts } from "./format";
import { t } from "./i18n";
import { icon, type IconName } from "./icons";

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
  setLastCheck(parts: LastCheckParts): void;
}

/** The label is visible only in the wide window mode (see the CSS). */
function labeled(button: HTMLButtonElement, label: string): HTMLButtonElement {
  button.append(el("span", "topbar-label", label));
  return button;
}

/** App icon, title, check now and the last check time on the left; home, events, SSH keys and settings on the right. */
export function createTopbar(
  checking: boolean,
  lastCheck: LastCheckParts,
  activeView: TopbarView,
  handlers: TopbarHandlers,
): Topbar {
  const header = el("header", "topbar");
  const logo = el("img", "topbar-logo");
  logo.src = appIconUrl;
  logo.alt = "";
  const title = el("h1", "topbar-title", t("appName"));

  const status = el("span", "topbar-status");
  const actions = el("div", "topbar-actions");
  const check = labeled(
    iconButton("check-button", t("checkNow"), icon("refresh")),
    t("checkNow"),
  );
  check.addEventListener("click", handlers.checkNow);

  const nav = (
    className: string,
    label: string,
    name: IconName,
    view: TopbarView,
    onClick: () => void,
  ): HTMLButtonElement => {
    const button = labeled(iconButton(className, label, icon(name)), label);
    button.setAttribute("aria-pressed", String(activeView === view));
    button.addEventListener("click", onClick);
    return button;
  };
  const home = nav(
    "home-button",
    t("openHome"),
    "home",
    "list",
    handlers.goHome,
  );
  const events = nav(
    "events-button",
    t("eventsTitle"),
    "bell",
    "events",
    handlers.toggleEvents,
  );
  const ssh = nav(
    "ssh-button",
    t("sshTitle"),
    "key",
    "ssh",
    handlers.toggleSsh,
  );
  const settings = nav(
    "settings-button",
    t("openSettings"),
    "settings",
    "settings",
    handlers.openSettings,
  );

  actions.append(home, events, ssh, settings);
  header.append(logo, title, check, status, actions);

  const setChecking = (value: boolean): void => {
    check.classList.toggle("is-spinning", value);
    check.setAttribute("aria-busy", String(value));
  };
  const setLastCheck = ({ prefix, value }: LastCheckParts): void => {
    status.replaceChildren(
      el("span", "topbar-status-prefix", prefix === "" ? "" : `${prefix} `),
      value,
    );
    status.title = `${prefix} ${value}`.trim();
  };
  setChecking(checking);
  setLastCheck(lastCheck);
  return { element: header, setChecking, setLastCheck };
}
