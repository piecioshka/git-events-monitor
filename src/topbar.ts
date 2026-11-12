import appIconUrl from "../src-tauri/icons/source.svg";
import { el, iconButton } from "./dom";
import { formatVersion } from "./format";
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
}

/** The label is visible only in the wide window mode (see the CSS). */
function labeled(button: HTMLButtonElement, label: string): HTMLButtonElement {
  button.append(el("span", "topbar-label", label));
  return button;
}

/** App icon, title, version and refresh on the left; home, events, SSH keys and settings on the right. */
export function createTopbar(
  version: string,
  checking: boolean,
  activeView: TopbarView,
  handlers: TopbarHandlers,
): Topbar {
  const header = el("header", "topbar");
  const logo = el("img", "topbar-logo");
  logo.src = appIconUrl;
  logo.alt = "";
  const title = el("h1", "topbar-title", t("appName"));
  // Right after the app name, on the left; never among the actions.
  const appVersion = el("span", "topbar-version", formatVersion(version));
  appVersion.id = "app-version";

  const actions = el("div", "topbar-actions");
  const checkLabel = el("span", "topbar-label", t("checkNow"));
  const check = iconButton("check-button", t("checkNow"), icon("refresh"));
  check.append(checkLabel);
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
  header.append(logo, title, appVersion, check, actions);

  const setChecking = (value: boolean): void => {
    const label = t(value ? "checking" : "checkNow");
    check.classList.toggle("is-spinning", value);
    check.disabled = value;
    check.setAttribute("aria-busy", String(value));
    check.setAttribute("aria-label", label);
    check.title = label;
    checkLabel.textContent = label;
  };
  setChecking(checking);
  return { element: header, setChecking };
}
