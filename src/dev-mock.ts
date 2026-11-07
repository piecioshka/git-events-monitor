// Development-only stand-in for the Tauri backend so the UI renders in a plain
// browser (`npm run vite:dev`). Loaded via a dynamic import behind
// `import.meta.env.DEV`, so production builds never include it.
// `?mock=empty` starts without workspaces, `?mock=checking` before the first check.
import type { Backend, RepoEvent, RepoStatus, Settings, Snapshot } from "./api";

const HOUR = 3600;
const now = Math.floor(Date.now() / 1000);

function event(
  kind: RepoEvent["kind"],
  refName: string,
  hoursAgo: number,
  count: number | null = null,
): RepoEvent {
  return { kind, refName, count, at: now - hoursAgo * HOUR };
}

function repo(
  partial: Partial<RepoStatus> & Pick<RepoStatus, "name" | "relativePath">,
): RepoStatus {
  const workspace = partial.workspace ?? "/Users/dev/projects";
  return {
    path: `${workspace}/${partial.relativePath}`,
    workspace,
    remoteUrl: `git@git.example.com:team/${partial.name}.git`,
    hasRemote: true,
    latestRemote: null,
    localHead: {
      branch: "main",
      detached: false,
      upstream: "origin/main",
      ahead: 0,
      behind: 0,
    },
    lastFetchAt: now - 300,
    error: null,
    events: [],
    ...partial,
  };
}

const sampleRepos: RepoStatus[] = [
  repo({
    name: "platform-core",
    relativePath: "platform-core",
    latestRemote: {
      sha: "4f2a9c1",
      branch: "origin/main",
      author: "Anna Kowalska",
      subject:
        "Fix race in session refresh when the token expires during upload",
      timestamp: now - 1200,
    },
    localHead: {
      branch: "main",
      detached: false,
      upstream: "origin/main",
      ahead: 0,
      behind: 3,
    },
    events: [
      event("newCommits", "origin/main", 0.3, 3),
      event("movedTag", "v2.4.0", 2),
      event("newBranch", "origin/feature/session-cache", 5),
      event("forcePush", "origin/feature/upload-retry", 26),
      event("newCommits", "origin/main", 30, 1),
      event("deletedBranch", "origin/hotfix/login", 50),
      event("newTag", "v2.4.0", 72),
    ],
  }),
  repo({
    name: "data-pipeline",
    relativePath: "data/data-pipeline",
    workspace: "/Users/dev/work",
    remoteUrl: "ssh://git@vpn-only.internal:7999/data/data-pipeline.git",
    lastFetchAt: now - 3 * HOUR,
    error: {
      kind: "vpn",
      message:
        "ssh: connect to host vpn-only.internal port 7999: Operation timed out\nfatal: Could not read from remote repository.",
    },
    latestRemote: {
      sha: "91bd0e7",
      branch: "origin/develop",
      author: "Piotr Nowak",
      subject: "Add nightly export job",
      timestamp: now - 20 * HOUR,
    },
    events: [event("newCommits", "origin/develop", 20, 12)],
  }),
  repo({
    name: "billing-api",
    relativePath: "clients/acme/billing-api",
    workspace: "/Users/dev/work",
    remoteUrl: "git@github.com:acme/billing-api.git",
    error: {
      kind: "sshKey",
      message:
        "git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository.",
    },
    localHead: {
      branch: "feature/invoices",
      detached: false,
      upstream: "origin/feature/invoices",
      ahead: 2,
      behind: 0,
    },
  }),
  repo({
    name: "design-tokens",
    relativePath: "design-tokens",
    latestRemote: {
      sha: "c0ffee1",
      branch: "origin/main",
      author: "Marta Wiśniewska",
      subject: "Bump contrast of muted text in dark palette",
      timestamp: now - 2 * HOUR,
    },
    localHead: {
      branch: "main",
      detached: false,
      upstream: "origin/main",
      ahead: 1,
      behind: 2,
    },
    events: [
      event("newCommits", "origin/main", 2, 2),
      event("newTag", "v1.8.0", 2),
    ],
  }),
  repo({
    name: "infra-terraform",
    relativePath: "ops/infra-terraform",
    latestRemote: {
      sha: "77aa210",
      branch: "origin/release/2026-11",
      author: "Tomasz Zieliński",
      subject: "Scale workers to 6 replicas",
      timestamp: now - 9 * HOUR,
    },
    localHead: {
      branch: null,
      detached: true,
      upstream: null,
      ahead: 0,
      behind: 0,
    },
    events: [event("newBranch", "origin/release/2026-11", 9)],
  }),
  repo({
    name: "notes",
    relativePath: "notes",
    remoteUrl: null,
    hasRemote: false,
    lastFetchAt: null,
    localHead: {
      branch: "main",
      detached: false,
      upstream: null,
      ahead: 0,
      behind: 0,
    },
  }),
  repo({
    name: "mobile-app",
    relativePath: "clients/acme/mobile-app",
    workspace: "/Users/dev/work",
    latestRemote: {
      sha: "5e5e5e5",
      branch: "origin/main",
      author: "Kasia Lewandowska",
      subject: "Release 3.2.1",
      timestamp: now - 4 * 24 * HOUR,
    },
    localHead: {
      branch: "experiment/offline-sync",
      detached: false,
      upstream: null,
      ahead: 0,
      behind: 0,
    },
    events: [event("deletedTag", "v3.2.1-rc1", 96)],
  }),
  repo({
    name: "scratch",
    relativePath: "sandbox/scratch",
    remoteUrl: null,
    hasRemote: false,
    lastFetchAt: null,
    localHead: null,
  }),
];

type Listener<T> = (value: T) => void;

export function createMockBackend(mode: string | null): Backend {
  let settings: Settings = {
    workspaces:
      mode === "empty" ? [] : ["/Users/dev/projects", "/Users/dev/work"],
    intervalMinutes: 5,
    backgroundEnabled: true,
    notificationsEnabled: true,
    trayVisible: true,
    launchAtLogin: true,
    language: "en",
    theme: null,
  };
  let snapshot: Snapshot =
    mode === "empty" || mode === "checking"
      ? { repos: [], lastCheckAt: null, checking: mode === "checking" }
      : { repos: sampleRepos, lastCheckAt: now - 120, checking: false };
  const snapshotListeners = new Set<Listener<Snapshot>>();

  const emit = (next: Snapshot): void => {
    snapshot = next;
    snapshotListeners.forEach((listener) => listener(snapshot));
  };

  return {
    getSettings: async () => settings,
    async saveSettings(next) {
      settings = {
        ...next,
        intervalMinutes: Math.min(120, Math.max(1, next.intervalMinutes)),
        workspaces: [...new Set(next.workspaces)],
      };
      return settings;
    },
    getSnapshot: async () => snapshot,
    async checkNow() {
      emit({ ...snapshot, checking: true });
      window.setTimeout(() => {
        const repos = settings.workspaces.length === 0 ? [] : sampleRepos;
        emit({
          repos,
          lastCheckAt: Math.floor(Date.now() / 1000),
          checking: false,
        });
      }, 1500);
    },
    async hideWindow() {},
    pickFolders: async () => ["/Users/dev/side-projects"],
    async onSnapshot(handler) {
      snapshotListeners.add(handler);
      return () => snapshotListeners.delete(handler);
    },
    async onNavigate() {
      return () => {};
    },
  };
}
