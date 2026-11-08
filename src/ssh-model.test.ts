import { afterEach, describe, expect, it } from "vitest";
import type { AgentKey, IdentityFile } from "./api";
import { setLanguage } from "./i18n";
import {
  agentKeyText,
  hostTarget,
  identityStatus,
  shortFingerprint,
  usedByLabel,
  visibleIdentityFiles,
} from "./ssh-model";

function file(overrides: Partial<IdentityFile>): IdentityFile {
  return {
    path: "~/.ssh/id_ed25519",
    exists: true,
    fingerprint: "SHA256:abc",
    inAgent: false,
    isDefault: false,
    ...overrides,
  };
}

afterEach(() => setLanguage("en"));

describe("identityStatus", () => {
  it("tells apart in agent, not in agent and missing", () => {
    expect(identityStatus(file({ inAgent: true }))).toBe("inAgent");
    expect(identityStatus(file({}))).toBe("notInAgent");
    expect(identityStatus(file({ fingerprint: null }))).toBe("notInAgent");
    expect(
      identityStatus(
        file({ exists: false, fingerprint: null, inAgent: false }),
      ),
    ).toBe("missing");
  });
});

describe("visibleIdentityFiles", () => {
  it("hides missing ssh defaults but keeps configured missing files", () => {
    const defaultPresent = file({ path: "~/.ssh/id_ed25519", isDefault: true });
    const defaultMissing = file({
      path: "~/.ssh/id_rsa",
      exists: false,
      fingerprint: null,
      isDefault: true,
    });
    const configuredMissing = file({
      path: "~/.ssh/id_old",
      exists: false,
      fingerprint: null,
    });
    const configured = file({ path: "~/.ssh/id_work" });
    expect(
      visibleIdentityFiles([
        defaultMissing,
        defaultPresent,
        configuredMissing,
        configured,
      ]),
    ).toEqual([defaultPresent, configuredMissing, configured]);
    expect(visibleIdentityFiles([defaultMissing])).toEqual([]);
  });
});

describe("shortFingerprint", () => {
  it("keeps the hash name and 12 characters", () => {
    expect(
      shortFingerprint("SHA256:fZ0wjhCVW9WvLYfzXLkK5kGAHXrQXUyKrnFwIGYokBY"),
    ).toBe("SHA256:fZ0wjhCVW9Wv…");
  });

  it("leaves short fingerprints alone", () => {
    expect(shortFingerprint("SHA256:abc")).toBe("SHA256:abc");
    expect(shortFingerprint("MD5:12")).toBe("MD5:12");
  });
});

describe("agentKeyText", () => {
  const key: AgentKey = {
    bits: 256,
    fingerprint: "SHA256:fZ0wjhCVW9WvLYfzXLkK5kGAHXrQXUyKrnFwIGYokBY",
    comment: "dev@laptop",
    keyType: "ED25519",
  };

  it("joins type, bits, short fingerprint and comment", () => {
    expect(agentKeyText(key)).toBe(
      "ED25519 · 256 · SHA256:fZ0wjhCVW9Wv… · dev@laptop",
    );
  });

  it("skips empty parts", () => {
    expect(agentKeyText({ ...key, bits: null, comment: "", keyType: "" })).toBe(
      "SHA256:fZ0wjhCVW9Wv…",
    );
  });
});

describe("hostTarget", () => {
  it("shows user@hostname when a user is set", () => {
    expect(hostTarget({ hostname: "github.com", user: "git" })).toBe(
      "git@github.com",
    );
    expect(hostTarget({ hostname: "github.com", user: null })).toBe(
      "github.com",
    );
  });
});

describe("usedByLabel", () => {
  it("uses English singular and plural", () => {
    expect(usedByLabel(1)).toBe("Used by 1 repository");
    expect(usedByLabel(3)).toBe("Used by 3 repositories");
  });

  it("uses Polish plural forms", () => {
    setLanguage("pl");
    expect(usedByLabel(1)).toBe("Używany przez 1 repozytorium");
    expect(usedByLabel(3)).toBe("Używany przez 3 repozytoria");
    expect(usedByLabel(5)).toBe("Używany przez 5 repozytoriów");
    expect(usedByLabel(12)).toBe("Używany przez 12 repozytoriów");
    expect(usedByLabel(22)).toBe("Używany przez 22 repozytoria");
  });
});
