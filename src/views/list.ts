import type { RepoStatus, Settings, Snapshot } from "../api";
import { el, iconButton } from "../dom";
import {
  describeEvent,
  errorLabel,
  formatAheadBehind,
  formatLocalChanges,
  formatDateTime,
} from "../format";
import { t, type MessageKey } from "../i18n";
import { icon } from "../icons";
import {
  listState,
  matchesFilter,
  parseRepoSort,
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
import { buildTree, type FolderNode, type TreeNode } from "../tree-model";

const MAX_DETAIL_EVENTS = 10;

export interface ListViewHandlers {
  addWorkspace(): void;
}

export interface ListView {
  element: HTMLElement;
  update(settings: Settings, snapshot: Snapshot): void;
  focusFilter(): void;
  toggleViewMode(): void;
  /** Clears the filter; returns false when it was already empty. */
  clearFilter(): boolean;
}

// Survives re-renders (language or theme switch, coming back from settings).
let filterText = "";
const expanded = new Set<string>();
const collapsedFolders = new Set<string>();
let viewMode: RepoViewMode = loadViewMode();
let repoSort: RepoSort = loadRepoSort();

const sortLabels: Record<RepoSort, MessageKey> = {
  status: "sortStatus",
  recent: "sortRecent",
  name: "sortName",
  behind: "sortBehind",
};

function subheaderText(snapshot: Snapshot): string {
  if (snapshot.checking) {
    return t("checking");
  }
  if (snapshot.lastCheckAt === null) {
    return t("lastCheckNever");
  }
  return t("lastCheck", { date: formatDateTime(snapshot.lastCheckAt) });
}

function repoCountText(count: number): string {
  return count === 1 ? t("repoCountOne") : t("repoCount", { count });
}

function remoteLine(repo: RepoStatus): HTMLElement {
  const line = el("div", "repo-line repo-remote");
  if (repo.error !== null) {
    line.classList.add("is-error");
    line.append(el("span", "repo-line-text", errorLabel(repo.error)));
    return line;
  }
  if (!repo.hasRemote) {
    line.classList.add("is-muted");
    line.append(el("span", "repo-line-text", t("noRemote")));
    return line;
  }
  const commit = repo.latestRemote;
  if (commit === null) {
    line.classList.add("is-muted");
    line.append(el("span", "repo-line-text", t("noRemoteBranches")));
    return line;
  }
  const text = el("span", "repo-line-text");
  text.append(
    el("span", "repo-branch", commit.branch),
    ` · ${commit.author} · `,
    el("span", "repo-subject", commit.subject),
  );
  text.title = `${commit.branch} · ${commit.author} · ${commit.subject}`;
  line.append(text, el("span", "repo-date", formatDateTime(commit.timestamp)));
  return line;
}

function localLine(repo: RepoStatus): HTMLElement {
  const line = el("div", "repo-line repo-local");
  const head = repo.localHead;
  if (head === null) {
    line.classList.add("is-muted");
    line.append(el("span", "repo-line-text", t("noCommits")));
    return line;
  }
  const text = el("span", "repo-line-text");
  if (head.branch !== null && !head.detached) {
    text.append(el("span", "repo-local-branch", head.branch), " ");
  }
  const sync = el("span", "repo-sync", formatAheadBehind(head));
  if (head.behind > 0 && head.upstream !== null) {
    sync.classList.add("is-behind");
  }
  text.append(sync);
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

function details(repo: RepoStatus): HTMLElement {
  const box = el("div", "repo-details");
  const list = el("dl", "details-list");
  detailRow(list, t("detailsPath"), repo.path);
  if (repo.remoteUrl !== null) {
    detailRow(list, t("detailsRemote"), repo.remoteUrl);
  }
  detailRow(
    list,
    t("detailsLastFetch"),
    repo.lastFetchAt === null ? t("never") : formatDateTime(repo.lastFetchAt),
  );
  if (repo.error !== null) {
    detailRow(list, t("detailsError"), repo.error.message, "is-error is-pre");
  }
  box.append(list, el("p", "details-heading", t("detailsEvents")));
  if (repo.events.length === 0) {
    box.append(el("p", "details-empty", t("detailsNoEvents")));
    return box;
  }
  const events = el("ul", "event-list");
  for (const event of repo.events.slice(0, MAX_DETAIL_EVENTS)) {
    const item = el("li", `event-item event-${event.kind}`);
    item.append(
      el("span", "event-date", formatDateTime(event.at)),
      el("span", "event-text", describeEvent(event)),
    );
    events.append(item);
  }
  box.append(events);
  return box;
}

function repoItem(repo: RepoStatus, showPath = true): HTMLElement {
  const status = repoStatusKind(repo);
  const isOpen = expanded.has(repo.path);
  const item = el("li", `repo status-${status}`);
  item.classList.toggle("is-open", isOpen);

  const row = el("button", "repo-row");
  row.type = "button";
  row.setAttribute("aria-expanded", String(isOpen));

  const head = el("div", "repo-head");
  head.append(el("span", "status-dot"), el("span", "repo-name", repo.name));
  if (showPath && repo.relativePath !== repo.name) {
    head.append(el("span", "repo-path", repo.relativePath));
  }
  head.append(icon("chevronRight"));
  row.append(head, remoteLine(repo), localLine(repo));
  row.addEventListener("click", () => {
    if (expanded.has(repo.path)) {
      expanded.delete(repo.path);
    } else {
      expanded.add(repo.path);
    }
    item.replaceWith(repoItem(repo, showPath));
  });

  item.append(row);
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
    if (collapsedFolders.has(node.id)) {
      collapsedFolders.delete(node.id);
    } else {
      collapsedFolders.add(node.id);
    }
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

function emptyState(message: string, extra?: HTMLElement): HTMLElement {
  const box = el("div", "empty-state");
  box.append(el("p", "empty-text", message));
  if (extra) {
    box.append(extra);
  }
  return box;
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
  const sortSelect = el("select", "sort-select");
  for (const mode of REPO_SORTS) {
    const option = el("option", "sort-option", t(sortLabels[mode]));
    option.value = mode;
    sortSelect.append(option);
  }
  sortSelect.value = repoSort;
  sortControl.append(el("span", "sort-label", t("sortLabel")), sortSelect);
  toolbar.append(sortControl, viewToggle);

  const body = el("div", "list-body");
  view.append(subheader, filterBox, toolbar, body);

  let current = { settings, snapshot };

  const renderBody = (): void => {
    const visible = sortRepos(
      current.snapshot.repos.filter((repo) => matchesFilter(repo, filterText)),
      repoSort,
    );
    const state = listState(
      current.settings.workspaces,
      current.snapshot,
      visible.length,
    );
    status.textContent = subheaderText(current.snapshot);
    count.textContent =
      current.snapshot.repos.length > 0
        ? repoCountText(current.snapshot.repos.length)
        : "";
    filterBox.hidden =
      state === "noWorkspaces" || current.snapshot.repos.length === 0;
    toolbar.hidden = filterBox.hidden;
    listButton.setAttribute("aria-pressed", String(viewMode === "list"));
    treeButton.setAttribute("aria-pressed", String(viewMode === "tree"));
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
        const spinner = el("span", "spinner");
        spinner.setAttribute("aria-hidden", "true");
        body.append(emptyState(t("checking"), spinner));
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
          const filtering = filterText.trim() !== "";
          list.append(
            ...buildTree(visible, repoComparator(repoSort)).map((node) =>
              treeItem(node, filtering),
            ),
          );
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
  sortSelect.addEventListener("change", () => {
    repoSort = parseRepoSort(sortSelect.value);
    saveRepoSort(repoSort);
    // A focused select would swallow the single-key shortcuts.
    sortSelect.blur();
    renderBody();
    body.scrollTop = 0;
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
