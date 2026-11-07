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

async function save(app: App, next: Settings): Promise<void> {
  try {
    app.settings = await app.backend.saveSettings(next);
    app.saveError = null;
  } catch (error) {
    app.saveError = String(error);
  }
  applySettings(app.settings);
  render(app);
}

function render(app: App): void {
  const route = currentRoute();
  app.route = route;
  app.topbar = createTopbar(
    app.settings.language,
    currentTheme(),
    app.snapshot.checking,
    {
      checkNow: () => void app.backend.checkNow(),
      toggleLanguage: () =>
        void save(app, {
          ...app.settings,
          language: app.settings.language === "en" ? "pl" : "en",
        }),
      toggleTheme: () =>
        void save(app, {
          ...app.settings,
          theme: oppositeTheme(currentTheme()),
        }),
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
      save: (next) => void save(app, next),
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
  const [settings, snapshot] = await Promise.all([
    backend.getSettings(),
    backend.getSnapshot(),
  ]);
  const app: App = {
    backend,
    root,
    settings,
    snapshot,
    route: currentRoute(),
    saveError: null,
    topbar: null,
    listView: null,
  };
  applySettings(settings);
  render(app);

  window.addEventListener("hashchange", () => {
    if (currentRoute() !== app.route) {
      render(app);
    }
  });
  onSystemThemeChange(() => render(app));
  await backend.onSnapshot((next) => {
    app.snapshot = next;
    app.topbar?.setChecking(next.checking);
    app.listView?.update(app.settings, next);
  });
  await backend.onNavigate((route) => {
    if (route === "settings") {
      navigate(app, "settings");
    }
  });
  installShortcuts({
    focusFilter: () => {
      navigate(app, "list");
      app.listView?.focusFilter();
    },
    checkNow: () => void backend.checkNow(),
    settings: () => navigate(app, "settings"),
    escape: () => escape(app),
  });
}

// Follow the system appearance until the stored settings arrive.
applyTheme(null);

const root = document.querySelector<HTMLElement>("#app");
if (root) {
  void start(root);
}
