import { describe, expect, it } from "vitest";
import {
  addWorkspaces,
  parseInterval,
  removeWorkspace,
  setSoundMuted,
  sortWorkspaces,
} from "./settings-model";

describe("parseInterval", () => {
  it("accepts whole minutes from 1 to 120", () => {
    expect(parseInterval("1")).toBe(1);
    expect(parseInterval(" 15 ")).toBe(15);
    expect(parseInterval("120")).toBe(120);
  });

  it("clamps whole numbers outside the range", () => {
    expect(parseInterval("0")).toBe(1);
    expect(parseInterval("500")).toBe(120);
    expect(parseInterval("-3")).toBe(1);
  });

  it("rejects anything that is not a whole number", () => {
    expect(parseInterval("")).toBeNull();
    expect(parseInterval("2.5")).toBeNull();
    expect(parseInterval("1e2")).toBeNull();
    expect(parseInterval("abc")).toBeNull();
    expect(parseInterval("5m")).toBeNull();
  });
});

describe("workspaces", () => {
  it("adds new folders without duplicates", () => {
    expect(addWorkspaces(["/a"], ["/b", "/a", "/b"])).toEqual(["/a", "/b"]);
  });

  it("removes a folder", () => {
    expect(removeWorkspace(["/a", "/b"], "/a")).toEqual(["/b"]);
  });
});

describe("sortWorkspaces", () => {
  it("orders workspaces by name without changing the input", () => {
    const input = ["/z", "/a/b", "/a"];
    expect(sortWorkspaces(input)).toEqual(["/a", "/a/b", "/z"]);
    expect(input).toEqual(["/z", "/a/b", "/a"]);
  });
});

describe("setSoundMuted", () => {
  it("mutes and unmutes one kind without duplicates", () => {
    expect(setSoundMuted(["newTag"], "forcePush", true)).toEqual([
      "newTag",
      "forcePush",
    ]);
    expect(setSoundMuted(["newTag"], "newTag", true)).toEqual(["newTag"]);
    expect(setSoundMuted(["newTag", "forcePush"], "newTag", false)).toEqual([
      "forcePush",
    ]);
  });
});
