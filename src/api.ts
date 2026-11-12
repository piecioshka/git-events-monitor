import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

// Types mirror src-tauri/src/model.rs (serde camelCase).

export type ColorTheme =
  | "catppuccinMocha"
  | "darcula"
  | "dracula"
  | "ember"
  | "forest"
  | "graphite"
  | "gruvboxDark"
  | "midnight"
  | "monokaiPro"
  | "monokaiProOctagon"
  | "monokaiProRistretto"
  | "monokaiProSpectrum"
  | "monokaiProMachine"
  | "monokaiProLight"
  | "monokaiProLightSun"
  | "monokaiClassic"
  | "nord"
  | "oneDark"
  | "plum"
  | "solarizedDark"
  | "tokyoNight";

export type WindowHeight = "short" | "medium" | "tall";

export type WindowWidth = "narrow" | "medium" | "wide";

export interface Settings {
  workspaces: string[];
  /** Full paths of repositories that are never checked or listed. */
  ignoredRepos: string[];
  intervalMinutes: number;
  backgroundEnabled: boolean;
  notificationsEnabled: boolean;
  trayVisible: boolean;
  launchAtLogin: boolean;
  windowWidth: WindowWidth;
  windowHeight: WindowHeight;
  colorTheme: ColorTheme;
  soundsEnabled: boolean;
  notificationSound: NotificationSound;
  /** Percent of the sound's full volume, 0-100. */
  soundVolume: number;
}

export type NotificationSound =
  | "basso"
  | "blow"
  | "bottle"
  | "frog"
  | "funk"
  | "glass"
  | "hero"
  | "morse"
  | "ping"
  | "pop"
  | "purr"
  | "sosumi"
  | "submarine"
  | "tink";

export type EventKind =
  | "newCommits"
  | "forcePush"
  | "newBranch"
  | "deletedBranch"
  | "newTag"
  | "deletedTag"
  | "movedTag";

export interface RepoEvent {
  kind: EventKind;
  refName: string;
  count: number | null;
  at: number;
  /** Page of this event; only on GitHub, and not for deleted refs. */
  url: string | null;
}

export type AccessErrorKind = "vpn" | "sshKey" | "other";

export interface AccessError {
  kind: AccessErrorKind;
  message: string;
  /** Host of the failing remote (SSH host or alias, or the URL host). */
  host: string | null;
}

export interface CommitInfo {
  sha: string;
  branch: string;
  author: string;
  subject: string;
  timestamp: number;
}

export interface LocalHead {
  branch: string | null;
  detached: boolean;
  upstream: string | null;
  ahead: number;
  behind: number;
}

export interface RepoStatus {
  path: string;
  name: string;
  workspace: string;
  relativePath: string;
  remoteUrl: string | null;
  hasRemote: boolean;
  latestRemote: CommitInfo | null;
  localHead: LocalHead | null;
  /** Known only for GitHub; false when unknown. */
  isPrivate: boolean;
  /** Web page of the repository, known only for GitHub. */
  webUrl: string | null;
  /** The key ssh offers first for this remote; null when it does not use SSH. */
  sshKey: string | null;
  untrackedFiles: number;
  unpushedCommits: number;
  lastFetchAt: number | null;
  error: AccessError | null;
  events: RepoEvent[];
}

export interface AppInfo {
  version: string;
  commit: string;
  commitTimestamp: number | null;
}

/** One place on the disk that holds files of the app. */
export interface AppLocation {
  path: string;
  /** For people to read: inside the home folder it starts with `~`. */
  display: string;
}

/** Texts of the native confirmation dialog of Uninstall. */
export interface UninstallTexts {
  message: string;
  detail: string;
  confirm: string;
  cancel: string;
}

export interface Snapshot {
  repos: RepoStatus[];
  lastCheckAt: number | null;
  checking: boolean;
}

// Mirrors src-tauri/src/ssh.rs.

export interface AgentKey {
  bits: number | null;
  fingerprint: string;
  comment: string;
  keyType: string;
}

export interface IdentityFile {
  /** As printed by `ssh -G`, with a leading `~` kept. */
  path: string;
  exists: boolean;
  fingerprint: string | null;
  inAgent: boolean;
  /** One of ssh's built-in defaults, not configured by the user. */
  isDefault: boolean;
}

export interface SshHost {
  alias: string;
  hostname: string;
  user: string | null;
  identitiesOnly: boolean;
  identityAgent: string | null;
  identityFiles: IdentityFile[];
  agentKeysMayWin: boolean;
  repos: string[];
}

export type AgentStatus = "ok" | "noKeys" | "unavailable";

export interface SshReport {
  agentKeys: AgentKey[];
  agentStatus: AgentStatus;
  hosts: SshHost[];
  generatedAt: number;
}

export type Unlisten = () => void;

export interface Backend {
  getSettings(): Promise<Settings>;
  saveSettings(settings: Settings): Promise<Settings>;
  getSnapshot(): Promise<Snapshot>;
  checkNow(): Promise<void>;
  previewSound(sound: NotificationSound, volume: number): Promise<void>;
  openGithubPage(url: string): Promise<void>;
  /** Fast-forward only; rejects with what git printed. */
  pullRepo(path: string): Promise<void>;
  /** Never forces; rejects with what git printed. */
  pushRepo(path: string): Promise<void>;
  getSshReport(): Promise<SshReport>;
  getAppInfo(): Promise<AppInfo>;
  /** The places that exist on this machine right now. */
  getLocations(): Promise<AppLocation[]>;
  /** Shows a listed location in Finder; rejects for any other path. */
  revealLocation(path: string): Promise<void>;
  /**
   * Asks in a native dialog, moves the app and its data to the Trash, then
   * quits. Resolves with false when cancelled; rejects outside the installed app.
   */
  uninstallApp(texts: UninstallTexts): Promise<boolean>;
  hideWindow(): Promise<void>;
  /** Opens the native folder picker; returns the chosen paths (empty when cancelled). */
  pickFolders(): Promise<string[]>;
  onSnapshot(handler: (snapshot: Snapshot) => void): Promise<Unlisten>;
  onNavigate(handler: (route: string) => void): Promise<Unlisten>;
}

function toPaths(selection: string | string[] | null): string[] {
  if (selection === null) {
    return [];
  }
  return Array.isArray(selection) ? selection : [selection];
}

const tauriBackend: Backend = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings) => invoke<Settings>("save_settings", { settings }),
  getSnapshot: () => invoke<Snapshot>("get_snapshot"),
  checkNow: () => invoke<void>("check_now"),
  previewSound: (sound, volume) =>
    invoke<void>("preview_sound", { sound, volume }),
  openGithubPage: (url) => invoke<void>("open_github_page", { url }),
  pullRepo: (path) => invoke<void>("pull_repo", { path }),
  pushRepo: (path) => invoke<void>("push_repo", { path }),
  getSshReport: () => invoke<SshReport>("get_ssh_report"),
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  getLocations: () => invoke<AppLocation[]>("get_locations"),
  revealLocation: (path) => invoke<void>("reveal_location", { path }),
  uninstallApp: (texts) => invoke<boolean>("uninstall_app", { texts }),
  hideWindow: () => invoke<void>("hide_window"),
  async pickFolders() {
    // Keeps the window from hiding while the native dialog has focus.
    await invoke<void>("set_dialog_open", { open: true });
    try {
      return toPaths(await open({ directory: true, multiple: true }));
    } finally {
      await invoke<void>("set_dialog_open", { open: false });
    }
  },
  onSnapshot: (handler) =>
    listen<Snapshot>("snapshot-updated", (event) => handler(event.payload)),
  onNavigate: (handler) =>
    listen<string>("navigate", (event) => handler(event.payload)),
};

function isTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

/** Real backend inside Tauri; in a plain browser during development an in-memory mock. */
export async function loadBackend(): Promise<Backend> {
  if (import.meta.env.DEV && !isTauri()) {
    const { createMockBackend } = await import("./dev-mock");
    return createMockBackend(
      new URLSearchParams(window.location.search).get("mock"),
    );
  }
  return tauriBackend;
}
