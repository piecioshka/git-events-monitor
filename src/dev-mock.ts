// Development-only stand-in for the Tauri backend so the UI renders in a plain
// browser (`npm run vite:dev`). Loaded via a dynamic import behind
// `import.meta.env.DEV`, so production builds never include it.
// `?mock=empty` starts without workspaces, `?mock=checking` before the first check.
import type {
  Backend,
  IdentityFile,
  RepoEvent,
  RepoStatus,
  Settings,
  Snapshot,
  SshReport,
} from "./api";

const HOUR = 3600;
const now = Math.floor(Date.now() / 1000);

function event(
  kind: RepoEvent["kind"],
  refName: string,
  hoursAgo: number,
  count: number | null = null,
): RepoEvent {
  return {
    kind,
    refName,
    count,
    at: now - hoursAgo * HOUR,
    actor: null,
    action: null,
  };
}

function githubEvent(
  kind: RepoEvent["kind"],
  refName: string,
  hoursAgo: number,
  actor: string,
  action: string | null = null,
): RepoEvent {
  return { ...event(kind, refName, hoursAgo), actor, action };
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
    untrackedFiles: 0,
    unpushedCommits: 0,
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
    untrackedFiles: 2,
    unpushedCommits: 3,
    events: [
      event("newCommits", "origin/main", 0.3, 3),
      githubEvent(
        "pullRequest",
        "#214 Add session cache",
        0.5,
        "anna-dev",
        "opened",
      ),
      githubEvent(
        "pullRequestReview",
        "#214 Add session cache",
        0.8,
        "tom-qa",
        "approved",
      ),
      githubEvent(
        "issue",
        "#198 Upload retries forever",
        1.2,
        "tom-qa",
        "closed",
      ),
      githubEvent(
        "issueComment",
        "#198 Upload retries forever",
        1.4,
        "anna-dev",
        "created",
      ),
      githubEvent("release", "v2.4.0", 1.8, "anna-dev", "published"),
      githubEvent("fork", "someone/platform-core", 3, "someone", "forked"),
      githubEvent("star", "", 4, "someone", "started"),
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
    remoteUrl: "ssh://git@git.example.com:7999/data/data-pipeline.git",
    lastFetchAt: now - 3 * HOUR,
    error: {
      kind: "vpn",
      host: "git.example.com",
      message:
        "ssh: connect to host git.example.com port 7999: Operation timed out\nfatal: Could not read from remote repository.",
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
    name: "payments-api",
    relativePath: "clients/acme/payments-api",
    workspace: "/Users/dev/work",
    remoteUrl: "git@github.com:acme/payments-api.git",
    error: {
      kind: "sshKey",
      host: "github.com",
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
    remoteUrl: "git@github.com-work:acme/mobile-app.git",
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
    name: "docs-site",
    relativePath: "sandbox/docs-site",
    remoteUrl: null,
    hasRemote: false,
    lastFetchAt: null,
    localHead: null,
  }),
];

function missingDefault(path: string): IdentityFile {
  return {
    path,
    exists: false,
    fingerprint: null,
    inAgent: false,
    isDefault: true,
  };
}

const sampleSshReport: SshReport = {
  agentStatus: "ok",
  agentKeys: [
    {
      bits: 256,
      fingerprint: "SHA256:Qm9vZW5Xb3JrS2V5MDFhYmNkZWZnaGlqa2xtbm9wcXI",
      comment: "dev@work-laptop",
      keyType: "ED25519",
    },
    {
      bits: 3072,
      fingerprint: "SHA256:UGVyc29uYWxSc2FLZXkwMmFiY2RlZmdoaWprbG1ub3A",
      comment: "personal",
      keyType: "RSA",
    },
  ],
  hosts: [
    {
      alias: "git.example.com",
      hostname: "git.example.com",
      user: "git",
      identitiesOnly: true,
      identityAgent: null,
      identityFiles: [
        {
          path: "~/.ssh/id_work",
          exists: true,
          fingerprint: "SHA256:Qm9vZW5Xb3JrS2V5MDFhYmNkZWZnaGlqa2xtbm9wcXI",
          inAgent: true,
          isDefault: false,
        },
      ],
      agentKeysMayWin: false,
      repos: [
        "data-pipeline",
        "design-tokens",
        "infra-terraform",
        "platform-core",
      ],
    },
    {
      alias: "github.com",
      hostname: "github.com",
      user: "git",
      identitiesOnly: false,
      identityAgent: null,
      identityFiles: [
        // No IdentityFile configured: ssh lists its defaults, the missing
        // ones are hidden in the view.
        missingDefault("~/.ssh/id_rsa"),
        missingDefault("~/.ssh/id_ecdsa"),
        missingDefault("~/.ssh/id_ecdsa_sk"),
        {
          path: "~/.ssh/id_ed25519",
          exists: true,
          fingerprint: "SHA256:SG9tZUxhcHRvcEtleTAzYWJjZGVmZ2hpamtsbW5vcHE",
          inAgent: false,
          isDefault: true,
        },
        missingDefault("~/.ssh/id_ed25519_sk"),
      ],
      agentKeysMayWin: true,
      repos: ["payments-api"],
    },
    {
      alias: "github.com-work",
      hostname: "github.com",
      user: "git",
      identitiesOnly: true,
      identityAgent: "~/.ssh/agent-work.sock",
      identityFiles: [
        {
          path: "~/.ssh/id_work_github",
          exists: true,
          fingerprint: "SHA256:V29ya0dpdGh1YktleTA0YWJjZGVmZ2hpamtsbW5vcHE",
          inAgent: false,
          isDefault: false,
        },
        {
          path: "~/.ssh/id_work_github_old",
          exists: false,
          fingerprint: null,
          inAgent: false,
          isDefault: false,
        },
      ],
      agentKeysMayWin: false,
      repos: ["mobile-app"],
    },
  ],
  generatedAt: now - 30,
};

const emptySshReport: SshReport = {
  agentStatus: "noKeys",
  agentKeys: [],
  hosts: [],
  generatedAt: now,
};

type Listener<T> = (value: T) => void;

export function createMockBackend(mode: string | null): Backend {
  let githubTokenSet = false;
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
      ? {
          repos: [],
          lastCheckAt: null,
          checking: mode === "checking",
          githubIssue: null,
        }
      : {
          repos: sampleRepos,
          lastCheckAt: now - 120,
          checking: false,
          githubIssue: null,
        };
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
          githubIssue: null,
        });
      }, 1500);
    },
    hasGithubToken: () => Promise.resolve(githubTokenSet),
    setGithubToken(token) {
      if (/\s/.test(token.trim())) {
        return Promise.reject("invalidToken");
      }
      githubTokenSet = true;
      return Promise.resolve();
    },
    deleteGithubToken() {
      githubTokenSet = false;
      return Promise.resolve();
    },
    getAppInfo: () =>
      Promise.resolve({
        version: "0.1.0",
        commit: "a1b2c3d",
        commitTimestamp: Math.floor(Date.now() / 1000),
      }),
    getSshReport: () =>
      new Promise((resolve) => {
        const report = mode === "empty" ? emptySshReport : sampleSshReport;
        window.setTimeout(
          () =>
            resolve({ ...report, generatedAt: Math.floor(Date.now() / 1000) }),
          600,
        );
      }),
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
