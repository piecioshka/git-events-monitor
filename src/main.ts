import "./styles.css";
import {
  loadBackend,
  type AppInfo,
  type Backend,
  type Settings,
  type Snapshot,
} from "./api";
import { setLanguage } from "./i18n";
import { installShortcuts } from "./shortcuts";
import { applyTheme, currentTheme, onSystemThemeChange } from "./theme";
import { createSaveQueue, type SaveQueue } from "./save-queue";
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
  githubTokenSet: boolean;
  githubError: string | null;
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

async function setGithubToken(app: App, token: string): Promise<void> {
  try {
    await app.backend.setGithubToken(token);
    app.githubTokenSet = true;
    app.githubError = null;
  } catch (error) {
    app.githubError = String(error);
  }
  render(app);
}

async function deleteGithubToken(app: App): Promise<void> {
  await app.backend.deleteGithubToken();
  app.githubTokenSet = false;
  app.githubError = null;
  app.snapshot = { ...app.snapshot, githubIssue: null };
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
    view = createSettingsView({
      settings: app.settings,
      appInfo: app.appInfo,
      theme: currentTheme(),
      saveError: app.saveError,
      githubTokenSet: app.githubTokenSet,
      githubIssue: app.snapshot.githubIssue,
      githubError: app.githubError,
      setGithubToken: (token) => void setGithubToken(app, token),
      deleteGithubToken: () => void deleteGithubToken(app),
      save: (update) => void save(app, update),
      pickFolders: () => app.backend.pickFolders(),
      back: () => navigate(app, app.lastTab),
    });
    app.root.replaceChildren(app.topbar.element, view);
    restoreScroll(app.root, offsets, previousRoute, route);
    return;
  }
  if (route === "ssh") {
    view = createSshView(app.ssh, () => navigate(app, "list"));
  } else if (route === "events") {
    view = createEventsView(app.snapshot, () => navigate(app, "list"));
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
    const githubIssueChanged = app.snapshot.githubIssue !== next.githubIssue;
    app.snapshot = next;
    if (app.route !== "ssh") {
      app.topbar?.setChecking(next.checking);
    }
    app.listView?.update(app.settings, next);
    // With a token saved the settings view has no field a re-render could clear.
    const showsGithubIssue =
      app.route === "settings" && app.githubTokenSet && githubIssueChanged;
    if (app.route === "events" || showsGithubIssue) {
      render(app);
    }
  });
  const [settings, fetched, appInfo, githubTokenSet] = await Promise.all([
    backend.getSettings(),
    backend.getSnapshot(),
    backend.getAppInfo(),
    backend.hasGithubToken(),
  ]);
  const ready: App = {
    backend,
    root,
    settings,
    appInfo,
    githubTokenSet,
    githubError: null,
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
    checkNow: () => refresh(ready),
    settings: () => navigate(ready, "settings"),
    showRepos: () => navigate(ready, "list"),
    showSsh: () => navigate(ready, "ssh"),
    showEvents: () => navigate(ready, "events"),
    toggleRepoView: () => ready.listView?.toggleViewMode(),
    escape: () => escape(ready),
  });
}

// Follow the system appearance until the stored settings arrive.
applyTheme(null);

const root = document.querySelector<HTMLElement>("#app");
if (root) {
  void start(root);
}
