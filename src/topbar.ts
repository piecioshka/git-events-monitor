import type { Language, Theme } from "./api";
import { el, iconButton } from "./dom";
import { t } from "./i18n";
import { icon } from "./icons";

export interface TopbarHandlers {
  checkNow(): void;
  toggleLanguage(): void;
  toggleTheme(): void;
  openSettings(): void;
}

export interface Topbar {
  element: HTMLElement;
  setChecking(checking: boolean): void;
}

const flags: Record<Language, string> = { en: "🇬🇧", pl: "🇵🇱" };

export function createTopbar(
  lang: Language,
  theme: Theme,
  checking: boolean,
  handlers: TopbarHandlers,
): Topbar {
  const header = el("header", "topbar");
  const title = el("h1", "topbar-title", t("appName"));

  const actions = el("div", "topbar-actions");
  const check = iconButton("check-button", t("checkNow"), icon("refresh"));
  check.addEventListener("click", handlers.checkNow);

  const language = el("button", "icon-button language-button", flags[lang]);
  language.type = "button";
  language.setAttribute("aria-label", t("switchLanguage"));
  language.title = t("switchLanguage");
  language.addEventListener("click", handlers.toggleLanguage);

  // The icon shows the theme the button switches to.
  const themeButton = iconButton(
    "theme-button",
    t("switchTheme"),
    icon(theme === "dark" ? "sun" : "moon"),
  );
  themeButton.addEventListener("click", handlers.toggleTheme);

  const settings = iconButton(
    "settings-button",
    t("openSettings"),
    icon("settings"),
  );
  settings.addEventListener("click", handlers.openSettings);

  actions.append(check, language, themeButton, settings);
  header.append(title, actions);

  const setChecking = (value: boolean): void => {
    check.classList.toggle("is-spinning", value);
    check.setAttribute("aria-busy", String(value));
  };
  setChecking(checking);
  return { element: header, setChecking };
}
