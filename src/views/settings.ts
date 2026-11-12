import type {
  AppInfo,
  AppLocation,
  ColorTheme,
  NotificationSound,
  Settings,
  UninstallTexts,
  WindowHeight,
  WindowWidth,
} from "../api";
import { el, iconButton, selectControl } from "../dom";
import { formatBuild, formatVersion, intervalUnit } from "../format";
import { t, type MessageKey } from "../i18n";
import { icon } from "../icons";
import { viewHeader } from "./header";
import {
  MAX_INTERVAL,
  MIN_INTERVAL,
  NOTIFICATION_SOUNDS,
  addWorkspaces,
  parseInterval,
  removeWorkspace,
  restoreRepo,
  sortWorkspaces,
} from "../settings-model";

export interface SettingsViewDeps {
  settings: Settings;
  appInfo: AppInfo;
  locations: AppLocation[];
  saveError: string | null;
  revealLocation(path: string): Promise<void>;
  uninstall(texts: UninstallTexts): Promise<boolean>;
  previewSound(sound: NotificationSound, volume: number): void;
  save(update: (current: Settings) => Settings): void;
  pickFolders(): Promise<string[]>;
}

type ToggleKey =
  | "backgroundEnabled"
  | "notificationsEnabled"
  | "trayVisible"
  | "launchAtLogin"
  | "soundsEnabled";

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
  const row = el("label", "settings-row");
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

function selectRow(label: MessageKey, select: HTMLSelectElement): HTMLElement {
  const row = el("label", "settings-row");
  row.append(el("span", "settings-label", t(label)), select);
  return row;
}

function heightRow(deps: SettingsViewDeps): HTMLElement {
  const options: ReadonlyArray<{ value: WindowHeight; label: string }> = [
    { value: "short", label: t("heightShort") },
    { value: "medium", label: t("heightMedium") },
    { value: "tall", label: t("heightTall") },
  ];
  const select = selectControl(options, deps.settings.windowHeight, (height) =>
    deps.save((current) => ({ ...current, windowHeight: height })),
  );
  return selectRow("windowHeight", select);
}

function themeRow(deps: SettingsViewDeps): HTMLElement {
  const options: ReadonlyArray<{ value: ColorTheme; label: string }> = [
    { value: "catppuccinMocha", label: t("themeCatppuccinMocha") },
    { value: "darcula", label: t("themeDarcula") },
    { value: "dracula", label: t("themeDracula") },
    { value: "ember", label: t("themeEmber") },
    { value: "forest", label: t("themeForest") },
    { value: "graphite", label: t("themeGraphite") },
    { value: "gruvboxDark", label: t("themeGruvboxDark") },
    { value: "midnight", label: t("themeMidnight") },
    { value: "monokaiPro", label: t("themeMonokaiPro") },
    { value: "monokaiProOctagon", label: t("themeMonokaiProOctagon") },
    { value: "monokaiProRistretto", label: t("themeMonokaiProRistretto") },
    { value: "monokaiProSpectrum", label: t("themeMonokaiProSpectrum") },
    { value: "monokaiProMachine", label: t("themeMonokaiProMachine") },
    { value: "monokaiProLight", label: t("themeMonokaiProLight") },
    { value: "monokaiProLightSun", label: t("themeMonokaiProLightSun") },
    { value: "monokaiClassic", label: t("themeMonokaiClassic") },
    { value: "nord", label: t("themeNord") },
    { value: "oneDark", label: t("themeOneDark") },
    { value: "plum", label: t("themePlum") },
    { value: "solarizedDark", label: t("themeSolarizedDark") },
    { value: "tokyoNight", label: t("themeTokyoNight") },
  ];
  const select = selectControl(
    options,
    deps.settings.colorTheme,
    (colorTheme) => deps.save((current) => ({ ...current, colorTheme })),
  );
  return selectRow("colorTheme", select);
}

function widthRow(deps: SettingsViewDeps): HTMLElement {
  const options: ReadonlyArray<{ value: WindowWidth; label: string }> = [
    { value: "narrow", label: t("widthNarrow") },
    { value: "medium", label: t("widthMedium") },
    { value: "wide", label: t("widthWide") },
  ];
  const select = selectControl(options, deps.settings.windowWidth, (width) =>
    deps.save((current) => ({ ...current, windowWidth: width })),
  );
  return selectRow("windowWidth", select);
}

function workspacesSection(deps: SettingsViewDeps): HTMLElement {
  const list = el("ul", "workspace-list");
  for (const path of sortWorkspaces(deps.settings.workspaces)) {
    const item = el("li", "workspace-item");
    const text = el("span", "workspace-path", path);
    text.title = path;
    const remove = iconButton(
      "workspace-remove",
      t("removeWorkspace", { path }),
      icon("trash"),
    );
    const confirmRemoval = (): void => {
      const yes = el("button", "button button-danger", t("removeConfirm"));
      yes.type = "button";
      yes.addEventListener("click", () => {
        deps.save((current) => ({
          ...current,
          workspaces: removeWorkspace(current.workspaces, path),
        }));
      });
      const no = el("button", "button", t("cancel"));
      no.type = "button";
      no.addEventListener("click", () => {
        confirmation.replaceWith(remove);
        remove.focus();
      });
      const confirmation = el("div", "workspace-confirm");
      confirmation.append(yes, no);
      remove.replaceWith(confirmation);
      no.focus();
    };
    remove.addEventListener("click", confirmRemoval);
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

/** Empty when nothing is ignored, so the section does not show at all. */
function ignoredReposSections(deps: SettingsViewDeps): HTMLElement[] {
  if (deps.settings.ignoredRepos.length === 0) {
    return [];
  }
  const list = el("ul", "workspace-list");
  for (const path of sortWorkspaces(deps.settings.ignoredRepos)) {
    const item = el("li", "workspace-item");
    const text = el("span", "workspace-path", path);
    text.title = path;
    const restore = el("button", "button", t("restoreRepo"));
    restore.type = "button";
    restore.setAttribute("aria-label", t("restoreRepoLabel", { path }));
    restore.addEventListener("click", () => {
      deps.save((current) => ({
        ...current,
        ignoredRepos: restoreRepo(current.ignoredRepos, path),
      }));
    });
    const actions = el("div", "workspace-confirm");
    actions.append(restore);
    item.append(text, actions);
    list.append(item);
  }
  const hint = el("p", "settings-hint", t("ignoredReposHint"));
  return [section("sectionIgnoredRepos", hint, list)];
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

function soundRow(deps: SettingsViewDeps): HTMLElement {
  const row = el("label", "settings-row sound-row");
  const select = selectControl(
    NOTIFICATION_SOUNDS,
    deps.settings.notificationSound,
    (notificationSound) => {
      deps.previewSound(notificationSound, deps.settings.soundVolume);
      deps.save((current) => ({ ...current, notificationSound }));
    },
  );
  select.disabled = !deps.settings.soundsEnabled;
  const preview = iconButton(
    "sound-preview",
    t("soundPreview"),
    icon("volume"),
  );
  preview.addEventListener("click", (event) => {
    event.preventDefault();
    deps.previewSound(
      deps.settings.notificationSound,
      deps.settings.soundVolume,
    );
  });
  row.append(el("span", "settings-label", t("soundChoice")), preview, select);
  return row;
}

function volumeRow(deps: SettingsViewDeps): HTMLElement {
  const row = el("label", "settings-row sound-row");
  const input = el("input", "volume-slider");
  input.type = "range";
  input.min = "0";
  input.max = "100";
  input.step = "5";
  input.value = String(deps.settings.soundVolume);
  input.disabled = !deps.settings.soundsEnabled;
  const value = el("span", "volume-value", `${input.value}%`);
  input.addEventListener("input", () => {
    value.textContent = `${input.value}%`;
  });
  input.addEventListener("change", () => {
    const soundVolume = Number(input.value);
    deps.previewSound(deps.settings.notificationSound, soundVolume);
    deps.save((current) => ({ ...current, soundVolume }));
  });
  row.append(el("span", "settings-label", t("soundVolume")), input, value);
  return row;
}

function soundsSection(deps: SettingsViewDeps): HTMLElement {
  return section(
    "sectionSounds",
    toggleRow(deps, "soundsEnabled", "soundsEnabled"),
    soundRow(deps),
    volumeRow(deps),
    el("p", "settings-hint", t("soundsHint")),
  );
}

/** Every place the app leaves on the disk, each with a Show in Finder button. */
function dataSection(deps: SettingsViewDeps): HTMLElement {
  const hint = el("p", "settings-hint", t("dataHint"));
  if (deps.locations.length === 0) {
    return section("sectionData", hint);
  }
  const list = el("ul", "workspace-list location-list");
  for (const location of deps.locations) {
    const item = el("li", "workspace-item location-item");
    const text = el("span", "workspace-path location-path", location.display);
    text.title = location.display;
    const reveal = el("button", "button location-reveal", t("showInFinder"));
    reveal.type = "button";
    reveal.setAttribute(
      "aria-label",
      t("showInFinderLabel", { path: location.display }),
    );
    reveal.addEventListener("click", () => {
      deps.revealLocation(location.path).catch((error: unknown) => {
        console.error("show in Finder failed", error);
      });
    });
    item.append(text, reveal);
    list.append(item);
  }
  return section("sectionData", hint, list);
}

/** The confirmation is a native dialog, so the texts travel with the request. */
function uninstallSection(deps: SettingsViewDeps): HTMLElement {
  const actions = el("div", "uninstall-actions");
  const error = el("p", "settings-error");
  error.hidden = true;
  const start = el("button", "button button-danger", t("uninstallButton"));
  start.type = "button";
  start.addEventListener("click", async () => {
    start.disabled = true;
    error.hidden = true;
    try {
      await deps.uninstall({
        message: t("uninstallDialogMessage"),
        detail: t("uninstallHint"),
        confirm: t("uninstallDialogConfirm"),
        cancel: t("cancel"),
      });
    } catch (reason) {
      error.textContent = String(reason);
      error.hidden = false;
    }
    start.disabled = false;
  });
  actions.append(start);

  return section(
    "sectionUninstall",
    el("p", "settings-hint", t("uninstallHint")),
    actions,
    error,
  );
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
    aboutRow("appVersion", formatVersion(info.version)),
    aboutRow("appBuild", formatBuild(info)),
  );
}

export function createSettingsView(deps: SettingsViewDeps): HTMLElement {
  const view = el("main", "view settings-view");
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
    ...ignoredReposSections(deps),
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
      themeRow(deps),
      widthRow(deps),
      heightRow(deps),
    ),
    soundsSection(deps),
    dataSection(deps),
    uninstallSection(deps),
    aboutSection(deps.appInfo),
  );
  view.append(viewHeader(t("settingsTitle")), body);
  return view;
}
