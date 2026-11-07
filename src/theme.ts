import type { Theme } from "./api";

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

let preference: Theme | null = null;

export function resolveTheme(
  setting: Theme | null,
  systemDark: boolean,
): Theme {
  return setting ?? (systemDark ? "dark" : "light");
}

export function currentTheme(): Theme {
  return resolveTheme(preference, darkQuery.matches);
}

/** `null` follows the system appearance and keeps following its changes. */
export function applyTheme(setting: Theme | null): void {
  preference = setting;
  document.documentElement.dataset.theme = currentTheme();
}

export function onSystemThemeChange(handler: () => void): void {
  darkQuery.addEventListener("change", () => {
    if (preference === null) {
      document.documentElement.dataset.theme = currentTheme();
      handler();
    }
  });
}

export function oppositeTheme(theme: Theme): Theme {
  return theme === "dark" ? "light" : "dark";
}
