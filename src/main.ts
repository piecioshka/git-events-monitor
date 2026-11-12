import "./styles.css";
import {
  loadBackend,
  type AppInfo,
  type AppLocation,
  type Backend,
  type Settings,
  type Snapshot,
} from "./api";
import { installShortcuts } from "./shortcuts";
import { createSaveQueue, type SaveQueue } from "./save-queue";
import { ignoreRepo } from "./settings-model";
import { createTopbar, type Topbar } from "./topbar";
import { createListView, type ListView } from "./views/list";
import { createEventsView } from "./views/events";
import { createSettingsView } from "./views/settings";
import { createSshView, type SshViewState } from "./views/ssh";

type Route = "list" | "ssh" | "events" | "settings";
type TabRoute = Exclude<Route, "settings">;

const HASHES: Record<Route, string> = {
  list: "#/",
  ssh: "#/ssh",
  events: "#/events",
  settings: "#/settings",
};

interface App {
  backend: Backend;
  root: HTMLElement;
  settings: Settings;
  appInfo: AppInfo;
  /** Shown in the Data section; read at the start and each time settings open. */
  locations: AppLocation[];
  snapshot: Snapshot;
  saves: SaveQueue<Settings>;
  route: Route;
  saveError: string | null;
  topbar: Topbar | null;
  listView: ListView | null;
  ssh: SshViewState;
  /** View to return to from settings. */
  lastTab: TabRoute;
}

function currentRoute(): Route {
  switch (window.location.hash) {
    case HASHES.settings:
      return "settings";
    case HASHES.ssh:
      return "ssh";
    case HASHES.events:
      return "events";
    default:
      return "list";
  }
}

/** Updates the hash and renders right away, so callers can act on the new view. */
function navigate(app: App, route: Route): void {
  const hash = HASHES[route];
  if (window.location.hash !== hash) {
    window.location.hash = hash;
  }
  if (app.route !== route) {
    render(app);
  }
}

/** Reads the SSH report again; the view shows the previous one meanwhile. */
async function loadSsh(app: App): Promise<void> {
  if (app.ssh.loading) {
    return;
  }
  app.ssh = { ...app.ssh, loading: true };
  renderIfSsh(app);
  try {
    const report = await app.backend.getSshReport();
    app.ssh = { loading: false, report, error: null };
  } catch (error) {
    app.ssh = { loading: false, report: null, error: String(error) };
  }
  renderIfSsh(app);
}

function renderIfSsh(app: App): void {
  if (app.route === "ssh") {
    render(app);
  }
}

/** Topbar refresh and `r`: a git check on the repositories tab, a new SSH report on the SSH tab. */
function refresh(app: App): void {
  if (currentRoute() === "ssh") {
    void loadSsh(app);
    return;
  }
  void app.backend.checkNow();
}

/** Caches and other folders appear while the app runs, so the list is not read once. */
async function loadLocations(app: App): Promise<void> {
  try {
    app.locations = await app.backend.getLocations();
  } catch (error) {
    console.error("reading the app locations failed", error);
    return;
  }
  if (app.route === "settings") {
    render(app);
  }
}

function applyColorTheme(settings: Settings): void {
  document.documentElement.dataset.theme = settings.colorTheme;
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
  applyColorTheme(app.settings);
  app.saveError = result.error;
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
  if (route !== "settings") {
    app.lastTab = route;
  }
  const sshNeverLoaded = app.ssh.report === null && app.ssh.error === null;
  const openingSsh = previousRoute !== "ssh" || sshNeverLoaded;
  if (route === "ssh" && openingSsh && !app.ssh.loading) {
    // Opening the tab reads a fresh report; loadSsh renders right away
    // (loading state) and again when the report arrives.
    void loadSsh(app);
    return;
  }
  app.topbar = createTopbar(
    app.appInfo.version,
    route === "ssh" ? app.ssh.loading : app.snapshot.checking,
    route,
    {
      checkNow: () => refresh(app),
      goHome: () => navigate(app, "list"),
      toggleEvents: () => navigate(app, route === "events" ? "list" : "events"),
      toggleSsh: () => navigate(app, route === "ssh" ? "list" : "ssh"),
      openSettings: () =>
        navigate(app, route === "settings" ? app.lastTab : "settings"),
    },
  );
  app.listView = null;
  let view: HTMLElement;
  if (route === "settings") {
    // Saving re-renders the view; arrow keys must keep moving the same slider.
    const sliderFocused =
      document.activeElement?.classList.contains("volume-slider") ?? false;
    view = createSettingsView({
      settings: app.settings,
      appInfo: app.appInfo,
      locations: app.locations,
      saveError: app.saveError,
      revealLocation: (path) => app.backend.revealLocation(path),
      uninstall: (texts) => app.backend.uninstallApp(texts),
      previewSound: (sound, volume) =>
        void app.backend.previewSound(sound, volume),
      save: (update) => void save(app, update),
      pickFolders: () => app.backend.pickFolders(),
    });
    app.root.replaceChildren(app.topbar.element, view);
    restoreScroll(app.root, offsets, previousRoute, route);
    if (sliderFocused) {
      view.querySelector<HTMLElement>(".volume-slider")?.focus();
    }
    if (previousRoute !== "settings") {
      void loadLocations(app);
    }
    return;
  }
  if (route === "ssh") {
    view = createSshView(app.ssh);
  } else if (route === "events") {
    view = createEventsView(app.snapshot);
  } else {
    app.listView = createListView(app.settings, app.snapshot, {
      addWorkspace: () => navigate(app, "settings"),
      runGitAction: (action, path) =>
        action === "pull"
          ? app.backend.pullRepo(path)
          : app.backend.pushRepo(path),
      ignoreRepo: (path) =>
        void save(app, (current) => ({
          ...current,
          ignoredRepos: ignoreRepo(current.ignoredRepos, path),
        })),
    });
    view = app.listView.element;
  }
  app.root.replaceChildren(app.topbar.element, view);
  restoreScroll(app.root, offsets, previousRoute, route);
}

function escape(app: App): void {
  if (currentRoute() === "settings") {
    navigate(app, app.lastTab);
    return;
  }
  if (currentRoute() === "ssh" || currentRoute() === "events") {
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
    if (app.route !== "ssh") {
      app.topbar?.setChecking(next.checking);
    }
    app.listView?.update(app.settings, next);
    if (app.route === "events") {
      render(app);
    }
  });
  const [settings, fetched, appInfo, locations] = await Promise.all([
    backend.getSettings(),
    backend.getSnapshot(),
    backend.getAppInfo(),
    backend.getLocations(),
  ]);
  applyColorTheme(settings);
  const ready: App = {
    backend,
    root,
    settings,
    appInfo,
    locations,
    snapshot: fetched,
    saves: createSaveQueue(settings, (next) => backend.saveSettings(next)),
    route: currentRoute(),
    saveError: null,
    topbar: null,
    listView: null,
    ssh: { loading: false, report: null, error: null },
    lastTab: "list",
  };
  app = ready;
  if (early !== null) {
    // An event raced the first fetch; read the state again to be sure.
    ready.snapshot = await backend.getSnapshot();
  }
  render(ready);

  window.addEventListener("hashchange", () => {
    if (currentRoute() !== ready.route) {
      render(ready);
    }
  });
  await backend.onNavigate((route) => {
    if (route === "settings") {
      navigate(ready, "settings");
    }
  });
  // Links open in the browser: the app window must never navigate away.
  root.addEventListener("click", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    const link = target?.closest<HTMLAnchorElement>("a.external-link");
    if (link) {
      event.preventDefault();
      void backend.openGithubPage(link.href);
    }
  });
  installShortcuts({
    focusFilter: () => {
      navigate(ready, "list");
      ready.listView?.focusFilter();
    },
    checkNow: () => refresh(ready),
    settings: () => navigate(ready, "settings"),
    showRepos: () => navigate(ready, "list"),
    showSsh: () => navigate(ready, "ssh"),
    showEvents: () => navigate(ready, "events"),
    toggleRepoView: () => ready.listView?.toggleViewMode(),
    escape: () => escape(ready),
  });
}

const root = document.querySelector<HTMLElement>("#app");
if (root) {
  void start(root);
}
