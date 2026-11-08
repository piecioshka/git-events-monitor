import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

// Types mirror src-tauri/src/model.rs (serde camelCase).

export type Language = "en" | "pl";
export type Theme = "light" | "dark";

export interface Settings {
  workspaces: string[];
  intervalMinutes: number;
  backgroundEnabled: boolean;
  notificationsEnabled: boolean;
  trayVisible: boolean;
  launchAtLogin: boolean;
  language: Language;
  theme: Theme | null;
}

export type GitEventKind =
  | "newCommits"
  | "forcePush"
  | "newBranch"
  | "deletedBranch"
  | "newTag"
  | "deletedTag"
  | "movedTag";

/** From the GitHub Events API; shown only in the Events view. */
export type GithubEventKind =
  | "pullRequest"
  | "pullRequestReview"
  | "pullRequestReviewComment"
  | "issue"
  | "issueComment"
  | "commitComment"
  | "release"
  | "discussion"
  | "discussionComment"
  | "fork"
  | "star"
  | "member"
  | "public"
  | "wiki";

export type EventKind = GitEventKind | GithubEventKind;

export interface RepoEvent {
  kind: EventKind;
  refName: string;
  count: number | null;
  at: number;
  /** GitHub login; only events from the GitHub API have one. */
  actor: string | null;
  /** GitHub action, e.g. "opened", "merged" or "approved". */
  action: string | null;
}

export type GithubIssue = "invalidToken" | "rateLimited" | "unreachable";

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

export interface Snapshot {
  repos: RepoStatus[];
  lastCheckAt: number | null;
  checking: boolean;
  githubIssue: GithubIssue | null;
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
  getSshReport(): Promise<SshReport>;
  getAppInfo(): Promise<AppInfo>;
  hasGithubToken(): Promise<boolean>;
  /** Rejects with "invalidToken" or a Keychain error message. */
  setGithubToken(token: string): Promise<void>;
  deleteGithubToken(): Promise<void>;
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
  getSshReport: () => invoke<SshReport>("get_ssh_report"),
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  hasGithubToken: () => invoke<boolean>("has_github_token"),
  setGithubToken: (token) => invoke<void>("set_github_token", { token }),
  deleteGithubToken: () => invoke<void>("delete_github_token"),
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
