import type { RepoStatus } from "./api";

export interface RepoNode {
  kind: "repo";
  repo: RepoStatus;
}

export interface FolderNode {
  kind: "folder";
  /** Full path of the folder; stable between checks. */
  id: string;
  label: string;
  children: TreeNode[];
  total: number;
  errors: number;
}

export type TreeNode = RepoNode | FolderNode;

export type RepoCompare = (a: RepoStatus, b: RepoStatus) => number;

interface FolderDraft {
  id: string;
  name: string;
  folders: Map<string, FolderDraft>;
  repos: RepoStatus[];
}

function newDraft(id: string, name: string): FolderDraft {
  return { id, name, folders: new Map(), repos: [] };
}

function lastSegment(path: string): string {
  return path.split("/").filter(Boolean).pop() ?? path;
}

function place(root: FolderDraft, repo: RepoStatus): void {
  let folder = root;
  for (const segment of repo.relativePath.split("/").slice(0, -1)) {
    let next = folder.folders.get(segment);
    if (!next) {
      next = newDraft(`${folder.id}/${segment}`, segment);
      folder.folders.set(segment, next);
    }
    folder = next;
  }
  folder.repos.push(repo);
}

function countOf(children: readonly TreeNode[]): {
  total: number;
  errors: number;
} {
  let total = 0;
  let errors = 0;
  for (const child of children) {
    total += child.kind === "repo" ? 1 : child.total;
    if (child.kind === "repo") {
      errors += child.repo.error === null ? 0 : 1;
    } else {
      errors += child.errors;
    }
  }
  return { total, errors };
}

function toNode(draft: FolderDraft, compare: RepoCompare): FolderNode {
  const folders = [...draft.folders.values()]
    .sort((a, b) => a.name.localeCompare(b.name))
    .map((folder) => toNode(folder, compare));
  const repos = [...draft.repos]
    .sort(compare)
    .map((repo): RepoNode => ({ kind: "repo", repo }));
  const only = folders[0];
  if (only && folders.length === 1 && repos.length === 0) {
    // A folder that only leads to one other folder adds a level and no information.
    return { ...only, label: `${draft.name}/${only.label}` };
  }
  const children = [...folders, ...repos];
  return {
    kind: "folder",
    id: draft.id,
    label: draft.name,
    children,
    ...countOf(children),
  };
}

/** Every folder of the tree, nested ones included. */
export function folderIds(nodes: readonly TreeNode[]): string[] {
  return nodes.flatMap((node) =>
    node.kind === "folder" ? [node.id, ...folderIds(node.children)] : [],
  );
}

function byName(a: RepoStatus, b: RepoStatus): number {
  return a.name.localeCompare(b.name);
}

/** One root per workspace, sorted by name; a workspace that is itself a repository is a leaf. */
export function buildTree(
  repos: readonly RepoStatus[],
  compare: RepoCompare = byName,
): TreeNode[] {
  const roots = new Map<string, FolderDraft | RepoStatus>();
  for (const repo of repos) {
    if (repo.relativePath === ".") {
      roots.set(repo.workspace, repo);
      continue;
    }
    let root = roots.get(repo.workspace);
    if (!root || !("folders" in root)) {
      root = newDraft(repo.workspace, lastSegment(repo.workspace));
      roots.set(repo.workspace, root);
    }
    place(root, repo);
  }
  const sorted = [...roots.entries()].sort(([a], [b]) => a.localeCompare(b));
  return sorted.map(([, root]): TreeNode =>
    "folders" in root ? toNode(root, compare) : { kind: "repo", repo: root },
  );
}
