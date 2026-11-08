import { describe, expect, it } from "vitest";
import {
  addWorkspaces,
  moveWorkspace,
  parseInterval,
  removeWorkspace,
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

describe("moveWorkspace", () => {
  const list = ["/a", "/b", "/c"];

  it("moves a workspace up and down", () => {
    expect(moveWorkspace(list, "/b", -1)).toEqual(["/b", "/a", "/c"]);
    expect(moveWorkspace(list, "/b", 1)).toEqual(["/a", "/c", "/b"]);
  });

  it("changes nothing past either end or for an unknown path", () => {
    expect(moveWorkspace(list, "/a", -1)).toEqual(list);
    expect(moveWorkspace(list, "/c", 1)).toEqual(list);
    expect(moveWorkspace(list, "/x", 1)).toEqual(list);
  });
});
