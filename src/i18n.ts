import type { Language } from "./api";

const en = {
  appName: "Git Events Monitor",
  checkNow: "Check now",
  openSettings: "Settings",
  lastCheck: "Last check: {date}",
  lastCheckNever: "Not checked yet",
  checking: "Checking...",
  repoCount: "{count} repositories",
  repoCountOne: "1 repository",
  filterPlaceholder: "Filter repositories",
  filterLabel: "Filter repositories by name or path",
  sortLabel: "Sort",
  sortStatus: "Problems first",
  sortRecent: "Newest commit",
  sortName: "Name",
  sortBehind: "Most commits to pull",
  viewList: "List view",
  viewTree: "Tree view",
  treeErrors: "Repositories with errors: {count}",
  shortcutToggleView: "Switch between list and tree",
  noWorkspaces: "No workspaces yet. Add a folder with your repositories.",
  addWorkspace: "Add workspace",
  noRepos: "No git repositories found in your workspaces.",
  noMatches: "No repositories match the filter.",
  noRemote: "no remote",
  noRemoteBranches: "no remote branches",
  noCommits: "no commits",
  inSync: "in sync",
  noUpstream: "no upstream",
  detachedHead: "detached HEAD",
  errorVpn: "No access - is VPN connected?",
  errorSshKey: "No access - missing SSH key",
  errorVpnHost: "No access to {host} - is VPN connected?",
  errorSshKeyHost: "No access to {host} - missing SSH key",
  errorOther: "Fetch failed",
  detailsPath: "Path",
  detailsRemote: "Remote",
  detailsLastFetch: "Last fetch",
  detailsError: "Error",
  detailsEvents: "Recent events",
  detailsNoEvents: "No events yet",
  never: "never",
  shortcutsTitle: "Keyboard shortcuts",
  shortcutHelp: "Show this list",
  shortcutFilter: "Focus the filter",
  sshTitle: "SSH keys",
  sshAgent: "Agent",
  sshNoKeys: "No keys loaded",
  sshAgentUnavailable: "SSH agent not available",
  sshLoading: "Reading SSH configuration...",
  sshLoadFailed: "Could not read the SSH configuration: {message}",
  sshGeneratedAt: "Read: {date}",
  sshHostCount: "Hosts: {count}",
  sshNoHosts: "No repositories use SSH remotes",
  sshInAgent: "in agent",
  sshNotInAgent: "not in agent",
  sshMissingFile: "file does not exist",
  sshNoIdentityFiles: "No identity files configured",
  sshAgentMayWin:
    "IdentitiesOnly is off, so ssh offers other agent keys before the keys that are not in the agent",
  sshUsedBy: "Used by {count} {noun}",
  shortcutRepos: "Show repositories",
  shortcutSsh: "Show SSH keys",
  shortcutEvents: "Show events",
  eventsTitle: "Events",
  eventsEmpty: "No events yet. They appear here when a remote changes.",
  shortcutCheck: "Check now (SSH keys: read again)",
  shortcutSettings: "Open settings",
  shortcutEscape: "Clear filter, go back or hide the window",
  close: "Close",
  settingsTitle: "Settings",
  back: "Back",
  sectionWorkspaces: "Workspaces",
  workspacesHint: "Folders scanned for git repositories.",
  removeWorkspace: "Remove {path}",
  sectionChecking: "Checking",
  backgroundEnabled: "Check in the background",
  interval: "Every",
  intervalHint: "Whole number from 1 to 120.",
  sectionGeneral: "General",
  notificationsEnabled: "Notifications",
  trayVisible: "Menu bar icon",
  launchAtLogin: "Launch at login",
  sectionLanguage: "Language",
  languageEnglish: "English",
  languagePolish: "Polski",
  sectionTheme: "Theme",
  sectionAbout: "About",
  appVersion: "Version",
  appBuild: "Build",
  themeLight: "Light",
  themeDark: "Dark",
  saveFailed: "Could not save settings: {message}",
};

export type MessageKey = keyof typeof en;

const pl: Record<MessageKey, string> = {
  appName: "Git Events Monitor",
  checkNow: "Sprawdź teraz",
  openSettings: "Ustawienia",
  lastCheck: "Ostatnie sprawdzenie: {date}",
  lastCheckNever: "Jeszcze nie sprawdzono",
  checking: "Sprawdzam...",
  repoCount: "Repozytoria: {count}",
  repoCountOne: "1 repozytorium",
  filterPlaceholder: "Filtruj repozytoria",
  filterLabel: "Filtruj repozytoria po nazwie lub ścieżce",
  sortLabel: "Sortuj",
  sortStatus: "Najpierw problemy",
  sortRecent: "Najnowszy commit",
  sortName: "Nazwa",
  sortBehind: "Najwięcej do pobrania",
  viewList: "Widok listy",
  viewTree: "Widok drzewa",
  treeErrors: "Repozytoria z błędami: {count}",
  shortcutToggleView: "Przełącz między listą a drzewem",
  noWorkspaces: "Brak katalogów roboczych. Dodaj folder z repozytoriami.",
  addWorkspace: "Dodaj katalog",
  noRepos: "W katalogach roboczych nie ma repozytoriów git.",
  noMatches: "Żadne repozytorium nie pasuje do filtra.",
  noRemote: "brak remote'a",
  noRemoteBranches: "brak gałęzi zdalnych",
  noCommits: "brak commitów",
  inSync: "aktualne",
  noUpstream: "brak upstreamu",
  detachedHead: "odłączony HEAD",
  errorVpn: "Brak dostępu - czy VPN jest podłączony?",
  errorSshKey: "Brak dostępu - brak klucza SSH",
  errorVpnHost: "Brak dostępu do {host} - czy VPN jest podłączony?",
  errorSshKeyHost: "Brak dostępu do {host} - brak klucza SSH",
  errorOther: "Błąd pobierania",
  detailsPath: "Ścieżka",
  detailsRemote: "Remote",
  detailsLastFetch: "Ostatni fetch",
  detailsError: "Błąd",
  detailsEvents: "Ostatnie zdarzenia",
  detailsNoEvents: "Brak zdarzeń",
  never: "nigdy",
  shortcutsTitle: "Skróty klawiszowe",
  shortcutHelp: "Pokaż tę listę",
  shortcutFilter: "Przejdź do filtra",
  sshTitle: "Klucze SSH",
  sshAgent: "Agent",
  sshNoKeys: "Brak załadowanych kluczy",
  sshAgentUnavailable: "Agent SSH niedostępny",
  sshLoading: "Odczytuję konfigurację SSH...",
  sshLoadFailed: "Nie udało się odczytać konfiguracji SSH: {message}",
  sshGeneratedAt: "Odczyt: {date}",
  sshHostCount: "Hosty: {count}",
  sshNoHosts: "Żadne repozytorium nie używa zdalnych repozytoriów przez SSH",
  sshInAgent: "w agencie",
  sshNotInAgent: "brak w agencie",
  sshMissingFile: "plik nie istnieje",
  sshNoIdentityFiles: "Brak skonfigurowanych plików kluczy",
  sshAgentMayWin:
    "IdentitiesOnly jest wyłączone, więc ssh proponuje inne klucze z agenta przed kluczami, których w agencie nie ma",
  sshUsedBy: "Używany przez {count} {noun}",
  shortcutRepos: "Pokaż repozytoria",
  shortcutSsh: "Pokaż klucze SSH",
  shortcutEvents: "Pokaż zdarzenia",
  eventsTitle: "Zdarzenia",
  eventsEmpty:
    "Brak zdarzeń. Pojawią się tu, gdy coś zmieni się na zdalnym repozytorium.",
  shortcutCheck: "Sprawdź teraz (klucze SSH: odczytaj ponownie)",
  shortcutSettings: "Otwórz ustawienia",
  shortcutEscape: "Wyczyść filtr, wróć lub schowaj okno",
  close: "Zamknij",
  settingsTitle: "Ustawienia",
  back: "Wróć",
  sectionWorkspaces: "Katalogi robocze",
  workspacesHint: "Foldery przeszukiwane w poszukiwaniu repozytoriów git.",
  removeWorkspace: "Usuń {path}",
  sectionChecking: "Sprawdzanie",
  backgroundEnabled: "Sprawdzaj w tle",
  interval: "Co",
  intervalHint: "Liczba całkowita od 1 do 120.",
  sectionGeneral: "Ogólne",
  notificationsEnabled: "Powiadomienia",
  trayVisible: "Ikona na pasku menu",
  launchAtLogin: "Uruchamiaj przy logowaniu",
  sectionLanguage: "Język",
  languageEnglish: "English",
  languagePolish: "Polski",
  sectionTheme: "Motyw",
  sectionAbout: "O aplikacji",
  appVersion: "Wersja",
  appBuild: "Build",
  themeLight: "Jasny",
  themeDark: "Ciemny",
  saveFailed: "Nie udało się zapisać ustawień: {message}",
};

export const dictionaries: Record<Language, Record<MessageKey, string>> = {
  en,
  pl,
};

let current: Language = "en";

export function setLanguage(lang: Language): void {
  current = lang;
}

export function getLanguage(): Language {
  return current;
}

export function t(
  key: MessageKey,
  vars?: Record<string, string | number>,
): string {
  const template = dictionaries[current][key];
  if (!vars) {
    return template;
  }
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in vars ? String(vars[name]) : match,
  );
}

/** Polish noun form for `n`: one (1), few (2-4 except 12-14), many (everything else). */
export function polishPlural(
  n: number,
  one: string,
  few: string,
  many: string,
): string {
  if (n === 1) {
    return one;
  }
  const last = n % 10;
  const lastTwo = n % 100;
  if (last >= 2 && last <= 4 && !(lastTwo >= 12 && lastTwo <= 14)) {
    return few;
  }
  return many;
}
