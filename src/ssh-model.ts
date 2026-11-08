import type { AgentKey, IdentityFile, SshHost } from "./api";
import { getLanguage, polishPlural, t } from "./i18n";

export type IdentityStatus = "inAgent" | "notInAgent" | "missing";

export function identityStatus(file: IdentityFile): IdentityStatus {
  if (!file.exists) {
    return "missing";
  }
  return file.inAgent ? "inAgent" : "notInAgent";
}

/** Files to show for a host: ssh's unconfigured defaults only when they exist. */
export function visibleIdentityFiles(files: IdentityFile[]): IdentityFile[] {
  return files.filter((file) => file.exists || !file.isDefault);
}

const FINGERPRINT_CHARS = 12;

/** `SHA256:` plus the first 12 characters of the hash, then an ellipsis. */
export function shortFingerprint(fingerprint: string): string {
  const colon = fingerprint.indexOf(":");
  const hash = fingerprint.slice(colon + 1);
  if (hash.length <= FINGERPRINT_CHARS) {
    return fingerprint;
  }
  return `${fingerprint.slice(0, colon + 1)}${hash.slice(0, FINGERPRINT_CHARS)}…`;
}

export function agentKeyText(key: AgentKey): string {
  return [
    key.keyType,
    key.bits === null ? "" : String(key.bits),
    shortFingerprint(key.fingerprint),
    key.comment,
  ]
    .filter((part) => part !== "")
    .join(" · ");
}

export function hostTarget(host: Pick<SshHost, "hostname" | "user">): string {
  return host.user === null ? host.hostname : `${host.user}@${host.hostname}`;
}

function repositoryNoun(count: number): string {
  if (getLanguage() === "pl") {
    return polishPlural(count, "repozytorium", "repozytoria", "repozytoriów");
  }
  return count === 1 ? "repository" : "repositories";
}

export function usedByLabel(count: number): string {
  return t("sshUsedBy", { count, noun: repositoryNoun(count) });
}
