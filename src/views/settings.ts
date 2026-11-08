import type { AppInfo, GithubIssue, Language, Settings, Theme } from "../api";
import { el, iconButton } from "../dom";
import { formatBuild, intervalUnit } from "../format";
import { t, type MessageKey } from "../i18n";
import { icon } from "../icons";
import {
  MAX_INTERVAL,
  MIN_INTERVAL,
  addWorkspaces,
  parseInterval,
  removeWorkspace,
} from "../settings-model";

export interface SettingsViewDeps {
  settings: Settings;
  appInfo: AppInfo;
  theme: Theme;
  saveError: string | null;
  githubTokenSet: boolean;
  githubIssue: GithubIssue | null;
  githubError: string | null;
  setGithubToken(token: string): void;
  deleteGithubToken(): void;
  save(update: (current: Settings) => Settings): void;
  pickFolders(): Promise<string[]>;
  back(): void;
}

type ToggleKey =
  | "backgroundEnabled"
  | "notificationsEnabled"
  | "trayVisible"
  | "launchAtLogin";

function section(title: MessageKey, ...children: HTMLElement[]): HTMLElement {
  const box = el("section", "settings-section");
  box.append(el("h3", "settings-heading", t(title)), ...children);
  return box;
}

function toggleRow(
  deps: SettingsViewDeps,
  key: ToggleKey,
  label: MessageKey,
): HTMLElement {
  const row = el("label", "settings-row switch-row");
  const input = el("input", "switch");
  input.type = "checkbox";
  input.setAttribute("role", "switch");
  input.checked = deps.settings[key];
  input.addEventListener("change", () => {
    const checked = input.checked;
    deps.save((current) => ({ ...current, [key]: checked }));
  });
  row.append(el("span", "settings-label", t(label)), input);
  return row;
}

function workspacesSection(deps: SettingsViewDeps): HTMLElement {
  const list = el("ul", "workspace-list");
  for (const path of deps.settings.workspaces) {
    const item = el("li", "workspace-item");
    const text = el("span", "workspace-path", path);
    text.title = path;
    const remove = iconButton(
      "workspace-remove",
      t("removeWorkspace", { path }),
      icon("trash"),
    );
    remove.addEventListener("click", () => {
      deps.save((current) => ({
        ...current,
        workspaces: removeWorkspace(current.workspaces, path),
      }));
    });
    item.append(text, remove);
    list.append(item);
  }

  const add = el("button", "button add-workspace");
  add.type = "button";
  add.append(icon("plus"), t("addWorkspace"));
  add.addEventListener("click", async () => {
    let picked: string[];
    try {
      picked = await deps.pickFolders();
    } catch (error) {
      console.error("folder picker failed", error);
      return;
    }
    if (picked.length > 0) {
      deps.save((current) => ({
        ...current,
        workspaces: addWorkspaces(current.workspaces, picked),
      }));
    }
  });

  const hint = el("p", "settings-hint", t("workspacesHint"));
  return deps.settings.workspaces.length > 0
    ? section("sectionWorkspaces", hint, list, add)
    : section("sectionWorkspaces", hint, add);
}

function intervalRow(deps: SettingsViewDeps): HTMLElement {
  const row = el("div", "settings-row interval-row");
  const label = el("label", "interval-label");
  const input = el("input", "interval-input");
  input.type = "number";
  input.min = String(MIN_INTERVAL);
  input.max = String(MAX_INTERVAL);
  input.step = "1";
  input.inputMode = "numeric";
  input.value = String(deps.settings.intervalMinutes);
  const unit = el(
    "span",
    "settings-unit",
    intervalUnit(deps.settings.intervalMinutes),
  );
  input.addEventListener("change", () => {
    const minutes = parseInterval(input.value);
    if (minutes === null) {
      input.value = String(deps.settings.intervalMinutes);
      input.classList.add("is-invalid");
      return;
    }
    input.value = String(minutes);
    input.classList.remove("is-invalid");
    if (minutes !== deps.settings.intervalMinutes) {
      deps.save((current) => ({ ...current, intervalMinutes: minutes }));
    }
  });
  label.append(el("span", "settings-label", t("interval")), input, unit);
  row.append(label);
  return row;
}

function choiceButton(
  className: string,
  label: string,
  content: SVGElement | string,
  pressed: boolean,
  onSelect: () => void,
): HTMLButtonElement {
  const button = iconButton(`choice-button ${className}`, label, content);
  button.setAttribute("aria-pressed", String(pressed));
  button.addEventListener("click", () => {
    if (!pressed) {
      onSelect();
    }
  });
  return button;
}

function languageSection(deps: SettingsViewDeps): HTMLElement {
  const group = el("div", "choice-group");
  const options: ReadonlyArray<{
    lang: Language;
    flag: string;
    label: MessageKey;
  }> = [
    { lang: "en", flag: "🇬🇧", label: "languageEnglish" },
    { lang: "pl", flag: "🇵🇱", label: "languagePolish" },
  ];
  for (const option of options) {
    group.append(
      choiceButton(
        "flag-choice",
        t(option.label),
        option.flag,
        deps.settings.language === option.lang,
        () => deps.save((current) => ({ ...current, language: option.lang })),
      ),
    );
  }
  return section("sectionLanguage", group);
}

function themeSection(deps: SettingsViewDeps): HTMLElement {
  const group = el("div", "choice-group");
  const options: ReadonlyArray<{
    theme: Theme;
    icon: "sun" | "moon";
    label: MessageKey;
  }> = [
    { theme: "light", icon: "sun", label: "themeLight" },
    { theme: "dark", icon: "moon", label: "themeDark" },
  ];
  for (const option of options) {
    group.append(
      choiceButton(
        "theme-choice",
        t(option.label),
        icon(option.icon),
        deps.theme === option.theme,
        () => deps.save((current) => ({ ...current, theme: option.theme })),
      ),
    );
  }
  return section("sectionTheme", group);
}

const githubIssueMessages: Record<GithubIssue, MessageKey> = {
  invalidToken: "githubIssueInvalidToken",
  rateLimited: "githubIssueRateLimited",
  unreachable: "githubIssueUnreachable",
};

function githubTokenForm(deps: SettingsViewDeps): HTMLElement {
  const form = el("form", "github-token-form");
  const input = el("input", "github-token-input interval-input");
  input.type = "password";
  input.autocomplete = "off";
  input.spellcheck = false;
  input.setAttribute("aria-label", t("githubTokenLabel"));
  input.placeholder = t("githubTokenLabel");
  const submit = el("button", "button", t("githubTokenSave"));
  submit.type = "submit";
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (input.value.trim() !== "") {
      deps.setGithubToken(input.value);
    }
  });
  form.append(input, submit);
  return form;
}

function githubTokenSaved(deps: SettingsViewDeps): HTMLElement {
  const row = el("div", "github-token-form");
  const remove = el("button", "button", t("githubTokenRemove"));
  remove.type = "button";
  remove.addEventListener("click", deps.deleteGithubToken);
  row.append(
    el("span", "settings-label github-token-status", t("githubTokenSaved")),
    remove,
  );
  return row;
}

function githubError(deps: SettingsViewDeps): HTMLElement | null {
  const message =
    deps.githubError === "invalidToken"
      ? t("githubTokenInvalid")
      : deps.githubError;
  if (message !== null) {
    return el("p", "settings-error", message);
  }
  return deps.githubTokenSet && deps.githubIssue !== null
    ? el("p", "settings-error", t(githubIssueMessages[deps.githubIssue]))
    : null;
}

function githubSection(deps: SettingsViewDeps): HTMLElement {
  const children = [
    el("p", "settings-hint", t("githubHint")),
    deps.githubTokenSet ? githubTokenSaved(deps) : githubTokenForm(deps),
  ];
  const error = githubError(deps);
  if (error !== null) {
    error.setAttribute("role", "alert");
    children.push(error);
  }
  return section("sectionGithub", ...children);
}

function aboutRow(label: MessageKey, value: string): HTMLElement {
  const row = el("div", "settings-row about-row");
  row.append(
    el("span", "about-label", t(label)),
    el("span", "about-value", value),
  );
  return row;
}

function aboutSection(info: AppInfo): HTMLElement {
  return section(
    "sectionAbout",
    aboutRow("appVersion", info.version),
    aboutRow("appBuild", formatBuild(info)),
  );
}

export function createSettingsView(deps: SettingsViewDeps): HTMLElement {
  const view = el("main", "view settings-view");
  const header = el("div", "view-header");
  const back = iconButton("back-button", t("back"), icon("arrowLeft"));
  back.addEventListener("click", deps.back);
  header.append(back, el("h2", "view-title", t("settingsTitle")));

  const body = el("div", "settings-body");
  if (deps.saveError !== null) {
    const banner = el(
      "p",
      "settings-error",
      t("saveFailed", { message: deps.saveError }),
    );
    banner.setAttribute("role", "alert");
    body.append(banner);
  }
  body.append(
    workspacesSection(deps),
    section(
      "sectionChecking",
      toggleRow(deps, "backgroundEnabled", "backgroundEnabled"),
      intervalRow(deps),
      el("p", "settings-hint", t("intervalHint")),
    ),
    section(
      "sectionGeneral",
      toggleRow(deps, "notificationsEnabled", "notificationsEnabled"),
      toggleRow(deps, "trayVisible", "trayVisible"),
      toggleRow(deps, "launchAtLogin", "launchAtLogin"),
    ),
    githubSection(deps),
    languageSection(deps),
    themeSection(deps),
    aboutSection(deps.appInfo),
  );
  view.append(header, body);
  return view;
}
