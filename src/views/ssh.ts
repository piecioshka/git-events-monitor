import type { AgentKey, IdentityFile, SshHost, SshReport } from "../api";
import { el, iconButton } from "../dom";
import { formatDateTime } from "../format";
import { t, type MessageKey } from "../i18n";
import { icon } from "../icons";
import {
  agentKeyText,
  hostTarget,
  identityStatus,
  visibleIdentityFiles,
  shortFingerprint,
  usedByLabel,
  type IdentityStatus,
} from "../ssh-model";

export interface SshViewState {
  loading: boolean;
  report: SshReport | null;
  error: string | null;
}

const statusLabels: Record<IdentityStatus, MessageKey> = {
  inAgent: "sshInAgent",
  notInAgent: "sshNotInAgent",
  missing: "sshMissingFile",
};

function emptyState(message: string, extra?: HTMLElement): HTMLElement {
  const box = el("div", "empty-state");
  box.append(el("p", "empty-text", message));
  if (extra) {
    box.append(extra);
  }
  return box;
}

function agentKeyItem(key: AgentKey): HTMLElement {
  const item = el("li", "ssh-agent-key", agentKeyText(key));
  item.title = [
    key.keyType,
    key.bits === null ? "" : String(key.bits),
    key.fingerprint,
    key.comment,
  ]
    .filter((part) => part !== "")
    .join(" · ");
  return item;
}

function agentSection(report: SshReport): HTMLElement {
  const section = el("section", "ssh-agent");
  section.append(el("h3", "ssh-heading", t("sshAgent")));
  if (report.agentStatus === "unavailable") {
    section.append(
      el("p", "ssh-agent-note is-error", t("sshAgentUnavailable")),
    );
    return section;
  }
  if (report.agentKeys.length === 0) {
    section.append(el("p", "ssh-agent-note is-muted", t("sshNoKeys")));
    return section;
  }
  const list = el("ul", "ssh-agent-keys");
  list.append(...report.agentKeys.map(agentKeyItem));
  section.append(list);
  return section;
}

function identityItem(file: IdentityFile): HTMLElement {
  const status = identityStatus(file);
  const item = el("li", `ssh-identity status-${status}`);
  const path = el("span", "ssh-identity-path", file.path);
  path.title = file.path;
  item.append(path);
  if (file.fingerprint !== null) {
    const fingerprint = el(
      "span",
      "ssh-fingerprint",
      shortFingerprint(file.fingerprint),
    );
    fingerprint.title = file.fingerprint;
    item.append(fingerprint);
  }
  item.append(el("span", "ssh-pill", t(statusLabels[status])));
  return item;
}

function hostCard(host: SshHost): HTMLElement {
  const card = el("li", "ssh-host");
  const head = el("div", "ssh-host-head");
  const title = el("span", "ssh-host-title");
  title.append(
    el("span", "ssh-host-alias", host.alias),
    el("span", "ssh-host-arrow", " → "),
    el("span", "ssh-host-target", hostTarget(host)),
  );
  title.title = `${host.alias} -> ${hostTarget(host)}`;
  const badge = el(
    "span",
    `ssh-badge ${host.identitiesOnly ? "is-on" : "is-off"}`,
    `IdentitiesOnly ${host.identitiesOnly ? "yes" : "no"}`,
  );
  head.append(title, badge);
  card.append(head);

  if (host.identityAgent !== null) {
    const agent = el(
      "p",
      "ssh-host-agent",
      `IdentityAgent ${host.identityAgent}`,
    );
    agent.title = host.identityAgent;
    card.append(agent);
  }

  const identityFiles = visibleIdentityFiles(host.identityFiles);
  if (identityFiles.length === 0) {
    card.append(el("p", "ssh-host-note is-muted", t("sshNoIdentityFiles")));
  } else {
    const files = el("ul", "ssh-identities");
    files.append(...identityFiles.map(identityItem));
    card.append(files);
  }

  if (host.agentKeysMayWin) {
    card.append(el("p", "ssh-warning", t("sshAgentMayWin")));
  }

  const usage = el("p", "ssh-usage");
  const names = host.repos.join(", ");
  const list = el("span", "ssh-usage-repos", names);
  list.title = names;
  usage.append(
    el("span", "ssh-usage-label", usedByLabel(host.repos.length)),
    list,
  );
  card.append(usage);
  return card;
}

function subheader(state: SshViewState): HTMLElement {
  const bar = el("div", "subheader");
  const status = el("span", "subheader-status");
  const count = el("span", "subheader-count");
  if (state.loading) {
    status.textContent = t("sshLoading");
  } else if (state.report !== null) {
    status.textContent = t("sshGeneratedAt", {
      date: formatDateTime(state.report.generatedAt),
    });
  }
  if (state.report !== null && state.report.hosts.length > 0) {
    count.textContent = t("sshHostCount", { count: state.report.hosts.length });
  }
  bar.append(status, count);
  return bar;
}

function body(state: SshViewState): HTMLElement {
  const box = el("div", "list-body ssh-body");
  if (state.error !== null) {
    box.append(emptyState(t("sshLoadFailed", { message: state.error })));
    return box;
  }
  const report = state.report;
  if (report === null) {
    const spinner = el("span", "spinner");
    spinner.setAttribute("aria-hidden", "true");
    box.append(emptyState(t("sshLoading"), spinner));
    return box;
  }
  box.append(agentSection(report));
  if (report.hosts.length === 0) {
    box.append(emptyState(t("sshNoHosts")));
    return box;
  }
  const hosts = el("ul", "ssh-hosts");
  hosts.append(...report.hosts.map(hostCard));
  box.append(hosts);
  return box;
}

export function createSshView(
  state: SshViewState,
  goBack: () => void,
): HTMLElement {
  const view = el("main", "view ssh-view");
  const header = el("div", "view-header");
  const back = iconButton("back-button", t("back"), icon("arrowLeft"));
  back.addEventListener("click", goBack);
  header.append(back, el("h2", "view-title", t("sshTitle")));
  view.append(header, subheader(state), body(state));
  return view;
}
