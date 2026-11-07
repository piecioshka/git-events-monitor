import "./styles.css";
import { loadBackend, type Backend, type Settings, type Snapshot } from "./api";
import { setLanguage } from "./i18n";
import { installShortcuts } from "./shortcuts";
import {
  applyTheme,
  currentTheme,
  onSystemThemeChange,
  oppositeTheme,
} from "./theme";
import { createSaveQueue, type SaveQueue } from "./save-queue";
import { createTopbar, type Topbar } from "./topbar";
import { createListView, type ListView } from "./views/list";
import { createSettingsView } from "./views/settings";

type Route = "list" | "settings";

const SETTINGS_HASH = "#/settings";

interface App {
  backend: Backend;
  root: HTMLElement;
  settings: Settings;
  snapshot: Snapshot;
  saves: SaveQueue<Settings>;
  route: Route;
  saveError: string | null;
  topbar: Topbar | null;
  listView: ListView | null;
}

function currentRoute(): Route {
  return window.location.hash === SETTINGS_HASH ? "settings" : "list";
}

/** Updates the hash and renders right away, so callers can act on the new view. */
function navigate(app: App, route: Route): void {
  const hash = route === "settings" ? SETTINGS_HASH : "#/";
  if (window.location.hash !== hash) {
    window.location.hash = hash;
  }
  if (app.route !== route) {
    render(app);
  }
}

function applySettings(settings: Settings): void {
  setLanguage(settings.language);
  document.documentElement.lang = settings.language;
  applyTheme(settings.theme);
}

async function save(
  app: App,
  update: (current: Settings) => Settings,
): Promise<void> {
  const result = await app.saves.enqueue(update);
  // Only the last save of a burst re-renders, so the view never shows a stale value.
  if (app.saves.pending() > 0) {
    return;
  }
  app.settings = result.value;
  app.saveError = result.error;
  applySettings(app.settings);
  render(app);
}

const SCROLL_CONTAINERS = [".settings-body", ".list-body"];

function scrollOffsets(root: HTMLElement): Map<string, number> {
  const offsets = new Map<string, number>();
  for (const selector of SCROLL_CONTAINERS) {
    const container = root.querySelector(selector);
    if (container) {
      offsets.set(selector, container.scrollTop);
    }
  }
  return offsets;
}

function restoreScroll(
  root: HTMLElement,
  before: Map<string, number>,
  previousRoute: Route,
  route: Route,
): void {
  if (previousRoute !== route) {
    return;
  }
  for (const [selector, top] of before) {
    const container = root.querySelector(selector);
    if (container) {
      container.scrollTop = top;
    }
  }
}

function render(app: App): void {
  const route = currentRoute();
  const previousRoute = app.route;
  const offsets = scrollOffsets(app.root);
  app.route = route;
  app.topbar = createTopbar(
    app.settings.language,
    currentTheme(),
    app.snapshot.checking,
    {
      checkNow: () => void app.backend.checkNow(),
      toggleLanguage: () =>
        void save(app, (current) => ({
          ...current,
          language: current.language === "en" ? "pl" : "en",
        })),
      toggleTheme: () =>
        void save(app, (current) => ({
          ...current,
          theme: oppositeTheme(currentTheme()),
        })),
      openSettings: () =>
        navigate(app, route === "settings" ? "list" : "settings"),
    },
  );
  app.listView = null;
  let view: HTMLElement;
  if (route === "settings") {
    view = createSettingsView({
      settings: app.settings,
      theme: currentTheme(),
      saveError: app.saveError,
      save: (update) => void save(app, update),
      pickFolders: () => app.backend.pickFolders(),
      back: () => navigate(app, "list"),
    });
  } else {
    app.listView = createListView(app.settings, app.snapshot, {
      addWorkspace: () => navigate(app, "settings"),
    });
    view = app.listView.element;
  }
  app.root.replaceChildren(app.topbar.element, view);
  restoreScroll(app.root, offsets, previousRoute, route);
}

function escape(app: App): void {
  if (currentRoute() === "settings") {
    navigate(app, "list");
    return;
  }
  if (app.listView?.clearFilter()) {
    return;
  }
  void app.backend.hideWindow();
}

async function start(root: HTMLElement): Promise<void> {
  const backend = await loadBackend();
  // Subscribe before the first fetch so no snapshot is lost in between.
  let app: App | null = null;
  let early: Snapshot | null = null;
  await backend.onSnapshot((next) => {
    if (!app) {
      early = next;
      return;
    }
    app.snapshot = next;
    app.topbar?.setChecking(next.checking);
    app.listView?.update(app.settings, next);
  });
  const [settings, fetched] = await Promise.all([
    backend.getSettings(),
    backend.getSnapshot(),
  ]);
  const ready: App = {
    backend,
    root,
    settings,
    snapshot: fetched,
    saves: createSaveQueue(settings, (next) => backend.saveSettings(next)),
    route: currentRoute(),
    saveError: null,
    topbar: null,
    listView: null,
  };
  app = ready;
  if (early !== null) {
    // An event raced the first fetch; read the state again to be sure.
    ready.snapshot = await backend.getSnapshot();
  }
  applySettings(settings);
  render(ready);

  window.addEventListener("hashchange", () => {
    if (currentRoute() !== ready.route) {
      render(ready);
    }
  });
  onSystemThemeChange(() => render(ready));
  await backend.onNavigate((route) => {
    if (route === "settings") {
      navigate(ready, "settings");
    }
  });
  installShortcuts({
    focusFilter: () => {
      navigate(ready, "list");
      ready.listView?.focusFilter();
    },
    checkNow: () => void backend.checkNow(),
    settings: () => navigate(ready, "settings"),
    escape: () => escape(ready),
  });
}

// Follow the system appearance until the stored settings arrive.
applyTheme(null);

const root = document.querySelector<HTMLElement>("#app");
if (root) {
  void start(root);
}
