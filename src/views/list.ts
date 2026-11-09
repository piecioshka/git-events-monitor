import type { RepoStatus, Settings, Snapshot } from "../api";
import {
  el,
  emptyState,
  externalLink,
  iconButton,
  selectControl,
  spinner,
  toggleMember,
} from "../dom";
import {
  errorLabel,
  formatAheadBehind,
  formatLocalChanges,
  lastCheckText,
  formatDateTime,
} from "../format";
import { commitUrl } from "../events-model";
import { t, type MessageKey } from "../i18n";
import { icon, type IconName } from "../icons";
import { eventText } from "./event-text";
import {
  canPull,
  canPush,
  hasProblem,
  isOutOfSync,
  listState,
  matchesFilter,
  repoComparator,
  repoStatusKind,
  REPO_SORTS,
  sortRepos,
  type RepoSort,
} from "../list-model";
import {
  loadRepoSort,
  loadViewMode,
  saveRepoSort,
  saveViewMode,
  type RepoViewMode,
} from "../list-prefs";
import {
  buildTree,
  folderIds,
  type FolderNode,
  type TreeNode,
} from "../tree-model";

const MAX_DETAIL_EVENTS = 10;

export type GitAction = "pull" | "push";

export interface ListViewHandlers {
  addWorkspace(): void;
  runGitAction(action: GitAction, path: string): Promise<void>;
  ignoreRepo(path: string): void;
}

export interface ListView {
  element: HTMLElement;
  update(settings: Settings, snapshot: Snapshot): void;
  focusFilter(): void;
  toggleViewMode(): void;
  /** Clears the filter; returns false when it was already empty. */
  clearFilter(): boolean;
}

// Survives re-renders (a new snapshot, coming back from settings).
let filterText = "";
const expanded = new Set<string>();
const collapsedFolders = new Set<string>();
let viewMode: RepoViewMode = loadViewMode();
let repoSort: RepoSort = loadRepoSort();

type StatusFilterId = "problems" | "unsynced";

let activeFilter: StatusFilterId | null = null;

const statusFilters: ReadonlyArray<{
  id: StatusFilterId;
  matches: (repo: RepoStatus) => boolean;
  iconName: IconName;
  label: MessageKey;
  title: MessageKey;
}> = [
  {
    id: "problems",
    matches: hasProblem,
    iconName: "alert",
    label: "problemsFilter",
    title: "problemsFilterTitle",
  },
  {
    id: "unsynced",
    matches: isOutOfSync,
    iconName: "unsynced",
    label: "unsyncedFilter",
    title: "unsyncedFilterTitle",
  },
];

const GIT_ACTIONS = ["pull", "push"] as const;

// Survive re-renders: a new snapshot rebuilds the list while an action is running.
const runningActions = new Map<string, GitAction>();
const actionErrors = new Map<string, string>();

const actionLabels: Record<
  GitAction,
  { idle: MessageKey; busy: MessageKey; title: MessageKey; icon: IconName }
> = {
  pull: { idle: "pull", busy: "pulling", title: "pullTitle", icon: "pull" },
  push: { idle: "push", busy: "pushing", title: "pushTitle", icon: "push" },
};

function availableAction(repo: RepoStatus): GitAction | null {
  const running = runningActions.get(repo.path);
  if (running !== undefined) {
    return running;
  }
  if (canPull(repo)) {
    return "pull";
  }
  return canPush(repo) ? "push" : null;
}

const sortLabels: Record<RepoSort, MessageKey> = {
  recent: "sortRecent",
  name: "sortName",
  behind: "sortBehind",
};

function repoCountText(count: number): string {
  return count === 1 ? t("repoCountOne") : t("repoCount", { count });
}

function textLine(
  kind: "repo-remote" | "repo-local",
  message: string,
  tone: "is-muted" | "is-error",
): HTMLElement {
  const line = el("div", `repo-line ${kind} ${tone}`);
  line.append(el("span", "repo-line-text", message));
  return line;
}

function remoteLine(repo: RepoStatus): HTMLElement {
  if (repo.error !== null) {
    return textLine("repo-remote", errorLabel(repo.error), "is-error");
  }
  if (!repo.hasRemote) {
    return textLine("repo-remote", t("noRemote"), "is-muted");
  }
  const commit = repo.latestRemote;
  if (commit === null) {
    return textLine("repo-remote", t("noRemoteBranches"), "is-muted");
  }
  const line = el("div", "repo-line repo-remote");
  const text = el("span", "repo-line-text");
  text.append(
    el("span", "repo-branch", commit.branch),
    ` · ${commit.author} · `,
    repo.webUrl === null
      ? el("span", "repo-subject", commit.subject)
      : externalLink(
          "repo-subject",
          commit.subject,
          commitUrl(repo.webUrl, commit.sha),
        ),
  );
  text.title = `${commit.branch} · ${commit.author} · ${commit.subject}`;
  line.append(text, el("span", "repo-date", formatDateTime(commit.timestamp)));
  return line;
}

function localLine(repo: RepoStatus): HTMLElement {
  const head = repo.localHead;
  if (head === null) {
    return textLine("repo-local", t("noCommits"), "is-muted");
  }
  const line = el("div", "repo-line repo-local");
  const text = el("span", "repo-line-text");
  if (head.branch !== null && !head.detached) {
    text.append(el("span", "repo-local-branch", head.branch), " ");
  }
  const sync = el("span", "repo-sync", formatAheadBehind(head));
  if (head.behind > 0 && head.upstream !== null) {
    sync.classList.add("is-behind");
  }
  text.append(sync);
  const action = availableAction(repo);
  if (action !== null) {
    text.append(" ", actionButton(repo, action));
  }
  const changes = formatLocalChanges(repo);
  if (changes.length > 0) {
    text.append(" · ", el("span", "repo-changes", changes.join(" · ")));
  }
  line.append(text);
  return line;
}

function detailRow(
  list: HTMLElement,
  label: string,
  value: string,
  valueClass = "",
): void {
  list.append(
    el("dt", "details-label", label),
    el("dd", `details-value ${valueClass}`.trim(), value),
  );
}

function ignoreButton(repo: RepoStatus): HTMLElement {
  const button = el("button", "button repo-ignore");
  button.type = "button";
  button.dataset.path = repo.path;
  button.title = t("ignoreRepoTitle");
  button.append(icon("eyeOff"), t("ignoreRepo"));
  return button;
}

function details(repo: RepoStatus): HTMLElement {
  const box = el("div", "repo-details");
  const list = el("dl", "details-list");
  detailRow(list, t("detailsPath"), repo.path);
  if (repo.remoteUrl !== null) {
    detailRow(list, t("detailsRemote"), repo.remoteUrl);
  }
  if (repo.webUrl !== null) {
    const value = el("dd", "details-value");
    value.append(externalLink("details-link", repo.webUrl, repo.webUrl));
    list.append(el("dt", "details-label", t("detailsRepository")), value);
  }
  if (repo.sshKey !== null) {
    detailRow(list, t("detailsSshKey"), repo.sshKey);
  }
  if (repo.error !== null) {
    detailRow(list, t("detailsError"), repo.error.message, "is-error is-pre");
  }
  box.append(
    list,
    ignoreButton(repo),
    el("p", "details-heading", t("detailsEvents")),
  );
  if (repo.events.length === 0) {
    box.append(el("p", "details-empty", t("detailsNoEvents")));
    return box;
  }
  const events = el("ul", "event-list");
  for (const event of repo.events.slice(0, MAX_DETAIL_EVENTS)) {
    const item = el("li", `event-item event-${event.kind}`);
    const text = el("span", "event-text");
    text.append(eventText(event));
    item.append(el("span", "event-date", formatDateTime(event.at)), text);
    events.append(item);
  }
  box.append(events);
  return box;
}

function actionButton(repo: RepoStatus, action: GitAction): HTMLElement {
  const isRunning = runningActions.has(repo.path);
  const labels = actionLabels[action];
  const button = el("button", "button repo-action");
  button.type = "button";
  button.dataset.path = repo.path;
  button.dataset.action = action;
  button.disabled = isRunning;
  button.title = t(labels.title, {
    branch: repo.localHead?.branch ?? "",
    upstream: repo.localHead?.upstream ?? "",
  });
  button.append(
    isRunning ? spinner() : icon(labels.icon),
    t(isRunning ? labels.busy : labels.idle),
  );
  return button;
}

function repoItem(repo: RepoStatus, showPath = true): HTMLElement {
  const status = repoStatusKind(repo);
  const isOpen = expanded.has(repo.path);
  const item = el("li", `repo status-${status}`);
  item.classList.toggle("is-open", isOpen);

  // A div, because the Pull and Push buttons cannot be nested in a button. The chevron
  // is the real control for the keyboard; the whole row also reacts to the mouse.
  const row = el("div", "repo-row");
  const toggle = iconButton("repo-toggle", repo.name, icon("chevronRight"));
  toggle.setAttribute("aria-expanded", String(isOpen));

  const head = el("div", "repo-head");
  head.append(el("span", "status-dot"), el("span", "repo-name", repo.name));
  if (repo.isPrivate) {
    head.append(el("span", "repo-badge", t("privateRepo")));
  }
  if (showPath && repo.relativePath !== repo.name) {
    head.append(el("span", "repo-path", repo.relativePath));
  }
  head.append(toggle);
  row.append(head, remoteLine(repo), localLine(repo));
  row.addEventListener("click", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    if (target?.closest(".repo-action, .external-link")) {
      return;
    }
    toggleMember(expanded, repo.path);
    item.replaceWith(repoItem(repo, showPath));
  });

  item.append(row);
  const actionError = actionErrors.get(repo.path);
  if (actionError !== undefined) {
    item.append(el("p", "repo-action-error", actionError));
  }
  if (isOpen) {
    item.append(details(repo));
  }
  return item;
}

function folderCounts(node: FolderNode): HTMLElement {
  const counts = el("span", "tree-folder-counts");
  if (node.errors > 0) {
    const errors = el("span", "tree-folder-errors", String(node.errors));
    errors.title = t("treeErrors", { count: node.errors });
    counts.append(errors);
  }
  counts.append(el("span", "tree-folder-total", String(node.total)));
  return counts;
}

/** While filtering every folder stays open, so a match is never hidden. */
function folderItem(node: FolderNode, forceOpen: boolean): HTMLElement {
  const isOpen = forceOpen || !collapsedFolders.has(node.id);
  const item = el("li", "tree-folder");
  item.classList.toggle("is-open", isOpen);

  const row = el("button", "tree-folder-row");
  row.type = "button";
  row.disabled = forceOpen;
  row.title = node.id;
  row.setAttribute("aria-expanded", String(isOpen));
  row.append(
    icon("chevronRight"),
    icon("folder"),
    el("span", "tree-folder-name", node.label),
    folderCounts(node),
  );
  row.addEventListener("click", () => {
    toggleMember(collapsedFolders, node.id);
    item.replaceWith(folderItem(node, forceOpen));
  });

  item.append(row);
  if (isOpen) {
    const children = el("ul", "tree-children");
    children.append(
      ...node.children.map((child) => treeItem(child, forceOpen)),
    );
    item.append(children);
  }
  return item;
}

function treeItem(node: TreeNode, forceOpen: boolean): HTMLElement {
  return node.kind === "repo"
    ? repoItem(node.repo, false)
    : folderItem(node, forceOpen);
}

export function createListView(
  settings: Settings,
  snapshot: Snapshot,
  handlers: ListViewHandlers,
): ListView {
  const view = el("main", "view list-view");

  const subheader = el("div", "subheader");
  const status = el("span", "subheader-status");
  const count = el("span", "subheader-count");
  subheader.append(status, count);

  const filterBox = el("div", "filter");
  const filter = el("input", "filter-input");
  filter.type = "search";
  filter.placeholder = t("filterPlaceholder");
  filter.setAttribute("aria-label", t("filterLabel"));
  filter.spellcheck = false;
  filter.autocomplete = "off";
  filter.value = filterText;
  filterBox.append(filter, el("kbd", "kbd filter-hint", "⌘K"));

  const toolbar = el("div", "list-toolbar");
  const viewToggle = el("div", "view-toggle");
  const listButton = iconButton("view-button", t("viewList"), icon("list"));
  const treeButton = iconButton(
    "view-button",
    t("viewTree"),
    icon("folderTree"),
  );
  viewToggle.append(listButton, treeButton);

  const sortControl = el("label", "sort-control");
  const sortSelect = selectControl(
    REPO_SORTS.map((mode) => ({ value: mode, label: t(sortLabels[mode]) })),
    repoSort,
    (mode) => {
      repoSort = mode;
      saveRepoSort(repoSort);
      renderBody();
      body.scrollTop = 0;
    },
  );
  sortControl.append(el("span", "sort-label", t("sortLabel")), sortSelect);

  const filterButtons = statusFilters.map((filter) => {
    const count = el("span", "status-filter-count");
    const button = el("button", `button status-filter ${filter.id}-filter`);
    button.type = "button";
    button.title = t(filter.title);
    button.setAttribute("aria-label", t(filter.label));
    button.append(
      icon(filter.iconName),
      el("span", "status-filter-label", t(filter.label)),
      count,
    );
    button.addEventListener("click", () => {
      activeFilter = activeFilter === filter.id ? null : filter.id;
      renderBody();
      body.scrollTop = 0;
    });
    return { filter, button, count };
  });

  const collapseButton = iconButton("collapse-all", "", "");
  let visibleFolderIds: string[] = [];
  collapseButton.addEventListener("click", () => {
    if (visibleFolderIds.every((id) => collapsedFolders.has(id))) {
      collapsedFolders.clear();
    } else {
      visibleFolderIds.forEach((id) => collapsedFolders.add(id));
    }
    renderBody();
    body.scrollTop = 0;
  });

  const toolbarActions = el("div", "list-toolbar-actions");
  toolbarActions.append(
    ...filterButtons.map(({ button }) => button),
    collapseButton,
    viewToggle,
  );
  toolbar.append(sortControl, toolbarActions);

  const body = el("div", "list-body");
  view.append(subheader, filterBox, toolbar, body);

  let current = { settings, snapshot };

  const renderBody = (): void => {
    const repos = current.snapshot.repos;
    // Applies only while something matches, so the list cannot end up empty.
    const applied = statusFilters.find(
      (filter) => filter.id === activeFilter && repos.some(filter.matches),
    );
    const visible = sortRepos(
      current.snapshot.repos.filter(
        (repo) =>
          matchesFilter(repo, filterText) &&
          (applied === undefined || applied.matches(repo)),
      ),
      repoSort,
    );
    for (const { filter, button, count } of filterButtons) {
      const matching = repos.filter(filter.matches).length;
      count.textContent = String(matching);
      button.disabled = matching === 0;
      button.setAttribute("aria-pressed", String(applied === filter));
    }
    const state = listState(
      current.settings.workspaces,
      current.snapshot,
      visible.length,
    );
    subheader.hidden = current.snapshot.repos.length === 0;
    status.textContent = lastCheckText(current.snapshot);
    count.textContent = repoCountText(current.snapshot.repos.length);
    filterBox.hidden =
      state === "noWorkspaces" || current.snapshot.repos.length === 0;
    toolbar.hidden = filterBox.hidden;
    listButton.setAttribute("aria-pressed", String(viewMode === "list"));
    treeButton.setAttribute("aria-pressed", String(viewMode === "tree"));
    const filtering = filterText.trim() !== "" || applied !== undefined;
    const tree =
      viewMode === "tree" ? buildTree(visible, repoComparator(repoSort)) : [];
    visibleFolderIds = folderIds(tree);
    const allCollapsed =
      visibleFolderIds.length > 0 &&
      visibleFolderIds.every((id) => collapsedFolders.has(id));
    const collapseLabel = t(
      allCollapsed ? "expandAllFolders" : "collapseAllFolders",
    );
    collapseButton.replaceChildren(
      icon(allCollapsed ? "expandAll" : "collapseAll"),
    );
    collapseButton.title = collapseLabel;
    collapseButton.setAttribute("aria-label", collapseLabel);
    collapseButton.hidden = viewMode !== "tree";
    collapseButton.disabled = filtering || visibleFolderIds.length === 0;
    const scrollTop = body.scrollTop;
    body.replaceChildren();
    switch (state) {
      case "noWorkspaces": {
        const add = el("button", "button button-primary");
        add.type = "button";
        add.append(icon("plus"), t("addWorkspace"));
        add.addEventListener("click", handlers.addWorkspace);
        body.append(emptyState(t("noWorkspaces"), add));
        return;
      }
      case "checking": {
        body.append(emptyState(t("checking"), spinner()));
        return;
      }
      case "noRepos":
        body.append(emptyState(t("noRepos")));
        return;
      case "noMatches":
        body.append(emptyState(t("noMatches")));
        return;
      case "list": {
        const list = el("ul", "repo-list");
        if (viewMode === "tree") {
          list.append(...tree.map((node) => treeItem(node, filtering)));
        } else {
          list.append(...visible.map((repo) => repoItem(repo)));
        }
        body.append(list);
        body.scrollTop = scrollTop;
      }
    }
  };

  const setViewMode = (mode: RepoViewMode): void => {
    viewMode = mode;
    saveViewMode(mode);
    renderBody();
    body.scrollTop = 0;
  };
  const run = async (action: GitAction, path: string): Promise<void> => {
    runningActions.set(path, action);
    actionErrors.delete(path);
    renderBody();
    try {
      await handlers.runGitAction(action, path);
    } catch (error) {
      actionErrors.set(path, String(error));
    }
    runningActions.delete(path);
    renderBody();
  };
  // One listener for all rows; they are rebuilt with every snapshot.
  body.addEventListener("click", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    const ignore = target?.closest<HTMLButtonElement>(".repo-ignore");
    if (ignore?.dataset.path !== undefined) {
      handlers.ignoreRepo(ignore.dataset.path);
      return;
    }
    const button = target?.closest<HTMLButtonElement>(".repo-action");
    const action = GIT_ACTIONS.find((a) => a === button?.dataset.action);
    const path = button?.dataset.path;
    if (action !== undefined && path !== undefined) {
      void run(action, path);
    }
  });

  listButton.addEventListener("click", () => setViewMode("list"));
  treeButton.addEventListener("click", () => setViewMode("tree"));

  filter.addEventListener("input", () => {
    filterText = filter.value;
    renderBody();
  });

  renderBody();

  return {
    element: view,
    update(nextSettings, nextSnapshot) {
      current = { settings: nextSettings, snapshot: nextSnapshot };
      const paths = new Set(nextSnapshot.repos.map((repo) => repo.path));
      for (const path of expanded) {
        if (!paths.has(path)) {
          expanded.delete(path);
        }
      }
      renderBody();
    },
    toggleViewMode() {
      setViewMode(viewMode === "list" ? "tree" : "list");
    },
    focusFilter() {
      filter.focus();
      filter.select();
    },
    clearFilter() {
      if (filterText === "") {
        return false;
      }
      filterText = "";
      filter.value = "";
      filter.blur();
      renderBody();
      return true;
    },
  };
}
