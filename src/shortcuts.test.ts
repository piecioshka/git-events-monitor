import { describe, expect, it } from "vitest";
import { resolveShortcut, type KeyInput } from "./shortcuts";

function key(k: string, overrides: Partial<KeyInput> = {}): KeyInput {
  return {
    key: k,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    inEditable: false,
    ...overrides,
  };
}

describe("resolveShortcut", () => {
  it("leaves Tab to the global listener, which blocks it", () => {
    expect(resolveShortcut(key("Tab"))).toBeNull();
    expect(resolveShortcut(key("Tab", { inEditable: true }))).toBeNull();
  });

  it("maps single keys outside text fields", () => {
    expect(resolveShortcut(key("?"))).toBe("help");
    expect(resolveShortcut(key("/"))).toBe("focusFilter");
    expect(resolveShortcut(key("r"))).toBe("checkNow");
    expect(resolveShortcut(key(","))).toBe("settings");
    expect(resolveShortcut(key("Escape"))).toBe("escape");
  });

  it("toggles the repository view with t outside text fields", () => {
    expect(resolveShortcut(key("t"))).toBe("toggleRepoView");
    expect(resolveShortcut(key("t", { inEditable: true }))).toBeNull();
    expect(resolveShortcut(key("t", { metaKey: true }))).toBeNull();
  });

  it("switches views with 1 and 2 outside text fields", () => {
    expect(resolveShortcut(key("1"))).toBe("showRepos");
    expect(resolveShortcut(key("2"))).toBe("showSsh");
    expect(resolveShortcut(key("3"))).toBe("showEvents");
    expect(resolveShortcut(key("2", { inEditable: true }))).toBeNull();
    expect(resolveShortcut(key("1", { metaKey: true }))).toBeNull();
  });

  it("ignores single keys while typing, except Escape", () => {
    expect(resolveShortcut(key("r", { inEditable: true }))).toBeNull();
    expect(resolveShortcut(key("/", { inEditable: true }))).toBeNull();
    expect(resolveShortcut(key("?", { inEditable: true }))).toBeNull();
    expect(resolveShortcut(key("Escape", { inEditable: true }))).toBe("escape");
  });

  it("focuses the filter with Cmd+K or Ctrl+K anywhere", () => {
    expect(resolveShortcut(key("k", { metaKey: true }))).toBe("focusFilter");
    expect(resolveShortcut(key("k", { ctrlKey: true, inEditable: true }))).toBe(
      "focusFilter",
    );
  });

  it("opens settings with Cmd+comma and leaves other modified keys alone", () => {
    expect(resolveShortcut(key(",", { metaKey: true }))).toBe("settings");
    expect(resolveShortcut(key("r", { metaKey: true }))).toBeNull();
  });
});
