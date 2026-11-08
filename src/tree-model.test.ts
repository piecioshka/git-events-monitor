import { describe, expect, it } from "vitest";
import type { RepoStatus } from "./api";
import { buildTree, type FolderNode, type TreeNode } from "./tree-model";

function repo(
  workspace: string,
  relativePath: string,
  hasError = false,
): RepoStatus {
  const name =
    relativePath === "."
      ? (workspace.split("/").pop() ?? "")
      : (relativePath.split("/").pop() ?? "");
  return {
    path: relativePath === "." ? workspace : `${workspace}/${relativePath}`,
    name,
    workspace,
    relativePath,
    remoteUrl: null,
    hasRemote: false,
    latestRemote: null,
    localHead: null,
    isPrivate: false,
    webUrl: null,
    sshKey: null,
    untrackedFiles: 0,
    unpushedCommits: 0,
    lastFetchAt: null,
    error: hasError ? { kind: "vpn", message: "x", host: null } : null,
    events: [],
  };
}

function folder(node: TreeNode | undefined): FolderNode {
  if (node?.kind !== "folder") {
    throw new Error("expected a folder");
  }
  return node;
}

function shape(node: TreeNode): unknown {
  return node.kind === "repo"
    ? node.repo.name
    : { [node.label]: node.children.map(shape) };
}

describe("buildTree", () => {
  it("nests repositories under their workspace and folders", () => {
    const tree = buildTree([
      repo("/w/work", "clients/acme/api"),
      repo("/w/work", "clients/beta/web"),
      repo("/w/work", "notes"),
    ]);
    expect(tree.map(shape)).toEqual([
      { work: [{ clients: [{ acme: ["api"] }, { beta: ["web"] }] }, "notes"] },
    ]);
  });

  it("merges folders that only lead to one other folder", () => {
    const tree = buildTree([
      repo("/w/work", "repos/gitlab/a"),
      repo("/w/work", "repos/gitlab/b"),
    ]);
    expect(tree.map(shape)).toEqual([{ "work/repos/gitlab": ["a", "b"] }]);
  });

  it("does not merge a folder that holds a repository", () => {
    const tree = buildTree([
      repo("/w/work", "a/one"),
      repo("/w/work", "a/b/two"),
      repo("/w/work", "c"),
    ]);
    expect(tree.map(shape)).toEqual([
      { work: [{ a: [{ b: ["two"] }, "one"] }, "c"] },
    ]);
  });

  it("puts folders before repositories, each sorted by name", () => {
    const tree = buildTree([
      repo("/w/work", "zeta"),
      repo("/w/work", "beta/x"),
      repo("/w/work", "alpha"),
      repo("/w/work", "gamma/y"),
    ]);
    expect(tree.map(shape)).toEqual([
      { work: [{ beta: ["x"] }, { gamma: ["y"] }, "alpha", "zeta"] },
    ]);
  });

  it("keeps workspaces apart, in order of first appearance", () => {
    const tree = buildTree([repo("/w/b", "x/one"), repo("/w/a", "y/two")]);
    expect(tree.map((node) => folder(node).label)).toEqual(["b/x", "a/y"]);
  });

  it("shows a workspace that is itself a repository as a repository", () => {
    const tree = buildTree([repo("/w/solo", ".")]);
    expect(tree.map(shape)).toEqual(["solo"]);
  });

  it("counts repositories and errors in nested folders", () => {
    const [root] = buildTree([
      repo("/w/work", "a/one", true),
      repo("/w/work", "a/two"),
      repo("/w/work", "b/three", true),
    ]);
    const top = folder(root);
    expect(top.total).toBe(3);
    expect(top.errors).toBe(2);
    expect(folder(top.children[0]).total).toBe(2);
    expect(folder(top.children[0]).errors).toBe(1);
  });

  it("gives every folder a stable id based on its full path", () => {
    const first = buildTree([
      repo("/w/work", "a/one"),
      repo("/w/work", "b/two"),
    ]);
    const second = buildTree([
      repo("/w/work", "b/two"),
      repo("/w/work", "a/one"),
    ]);
    expect(folder(first[0]).id).toBe(folder(second[0]).id);
    expect(folder(folder(first[0]).children[0]).id).toBe("/w/work/a");
  });
});

describe("buildTree workspace order", () => {
  const repos = [repo("/b", "one"), repo("/a", "two"), repo("/c", "three")];
  const roots = (workspaces?: string[]): string[] =>
    buildTree(repos, undefined, workspaces).map((node) => folder(node).id);

  it("follows the configured order and puts unknown workspaces last", () => {
    expect(roots(["/a", "/b", "/c"])).toEqual(["/a", "/b", "/c"]);
    expect(roots(["/c", "/a"])).toEqual(["/c", "/a", "/b"]);
  });

  it("keeps the order of appearance without a configured order", () => {
    expect(roots()).toEqual(["/b", "/a", "/c"]);
  });
});
