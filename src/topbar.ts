import { el, iconButton } from "./dom";
import { t } from "./i18n";
import { icon } from "./icons";

export interface TopbarHandlers {
  checkNow(): void;
  openSettings(): void;
}

export interface Topbar {
  element: HTMLElement;
  setChecking(checking: boolean): void;
}

/** Title, check now and settings; language and theme live in Settings. */
export function createTopbar(
  checking: boolean,
  handlers: TopbarHandlers,
): Topbar {
  const header = el("header", "topbar");
  const title = el("h1", "topbar-title", t("appName"));

  const actions = el("div", "topbar-actions");
  const check = iconButton("check-button", t("checkNow"), icon("refresh"));
  check.addEventListener("click", handlers.checkNow);

  const settings = iconButton(
    "settings-button",
    t("openSettings"),
    icon("settings"),
  );
  settings.addEventListener("click", handlers.openSettings);

  actions.append(check, settings);
  header.append(title, actions);

  const setChecking = (value: boolean): void => {
    check.classList.toggle("is-spinning", value);
    check.setAttribute("aria-busy", String(value));
  };
  setChecking(checking);
  return { element: header, setChecking };
}
