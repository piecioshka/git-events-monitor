import type { AppInfo, Settings, WindowWidth } from "../api";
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
  saveError: string | null;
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

const widthOptions: ReadonlyArray<{ value: WindowWidth; label: MessageKey }> = [
  { value: "narrow", label: "widthNarrow" },
  { value: "medium", label: "widthMedium" },
  { value: "wide", label: "widthWide" },
];

function widthRow(deps: SettingsViewDeps): HTMLElement {
  const row = el("label", "settings-row switch-row");
  const select = el("select", "sort-select");
  for (const { value, label } of widthOptions) {
    const option = el("option", "sort-option", t(label));
    option.value = value;
    option.selected = value === deps.settings.windowWidth;
    select.append(option);
  }
  select.addEventListener("change", () => {
    const chosen = widthOptions.find((o) => o.value === select.value);
    // A focused select would swallow the single-key shortcuts.
    select.blur();
    if (chosen) {
      deps.save((current) => ({ ...current, windowWidth: chosen.value }));
    }
  });
  row.append(el("span", "settings-label", t("windowWidth")), select);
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
      widthRow(deps),
    ),
    aboutSection(deps.appInfo),
  );
  view.append(header, body);
  return view;
}
