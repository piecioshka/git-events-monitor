import { el } from "./dom";
import { t, type MessageKey } from "./i18n";

export type ShortcutAction =
  | "blockTab"
  | "help"
  | "focusFilter"
  | "checkNow"
  | "settings"
  | "escape"
  | "showRepos"
  | "showSsh"
  | "showEvents"
  | "toggleRepoView";

export interface KeyInput {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  inEditable: boolean;
}

export function resolveShortcut(input: KeyInput): ShortcutAction | null {
  if (input.key === "Tab") {
    return "blockTab";
  }
  if (input.key === "Escape") {
    return "escape";
  }
  const modified = input.metaKey || input.ctrlKey;
  if (modified && !input.altKey && input.key.toLowerCase() === "k") {
    return "focusFilter";
  }
  if (input.metaKey && !input.ctrlKey && !input.altKey && input.key === ",") {
    return "settings";
  }
  if (modified || input.altKey || input.inEditable) {
    return null;
  }
  switch (input.key) {
    case "?":
      return "help";
    case "/":
      return "focusFilter";
    case "r":
      return "checkNow";
    case ",":
      return "settings";
    case "1":
      return "showRepos";
    case "2":
      return "showSsh";
    case "3":
      return "showEvents";
    case "t":
      return "toggleRepoView";
    default:
      return null;
  }
}

function isEditable(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
}

export type ShortcutHandlers = Record<
  Exclude<ShortcutAction, "blockTab" | "help">,
  () => void
>;

const cheatsheetRows: ReadonlyArray<{ keys: string[]; label: MessageKey }> = [
  { keys: ["?"], label: "shortcutHelp" },
  { keys: ["/", "⌘K"], label: "shortcutFilter" },
  { keys: ["1"], label: "shortcutRepos" },
  { keys: ["2"], label: "shortcutSsh" },
  { keys: ["3"], label: "shortcutEvents" },
  { keys: ["T"], label: "shortcutToggleView" },
  { keys: ["R"], label: "shortcutCheck" },
  { keys: [",", "⌘,"], label: "shortcutSettings" },
  { keys: ["Esc"], label: "shortcutEscape" },
];

let cheatsheet: HTMLDialogElement | null = null;
let focusBeforeCheatsheet: Element | null = null;

function buildCheatsheet(): HTMLDialogElement {
  const dialog = el("dialog", "cheatsheet");
  dialog.setAttribute("aria-labelledby", "cheatsheet-title");
  const title = el("h2", "cheatsheet-title", t("shortcutsTitle"));
  title.id = "cheatsheet-title";
  const list = el("dl", "cheatsheet-list");
  for (const row of cheatsheetRows) {
    const keys = el("dt", "cheatsheet-keys");
    row.keys.forEach((k, index) => {
      if (index > 0) {
        keys.append(el("span", "cheatsheet-or", "/"));
      }
      keys.append(el("kbd", "kbd", k));
    });
    list.append(keys, el("dd", "cheatsheet-label", t(row.label)));
  }
  const close = el("button", "button cheatsheet-close", t("close"));
  close.type = "button";
  close.addEventListener("click", () => dialog.close());
  dialog.append(title, list, close);
  dialog.addEventListener("close", () => {
    dialog.remove();
    cheatsheet = null;
    if (focusBeforeCheatsheet instanceof HTMLElement) {
      focusBeforeCheatsheet.focus();
    }
  });
  return dialog;
}

export function openCheatsheet(): void {
  if (cheatsheet) {
    return;
  }
  focusBeforeCheatsheet = document.activeElement;
  cheatsheet = buildCheatsheet();
  document.body.append(cheatsheet);
  cheatsheet.showModal();
}

/** Global keys: Tab never moves focus (desktop app), the rest maps to app actions. */
export function installShortcuts(handlers: ShortcutHandlers): void {
  document.addEventListener("keydown", (event) => {
    const action = resolveShortcut({
      key: event.key,
      metaKey: event.metaKey,
      ctrlKey: event.ctrlKey,
      altKey: event.altKey,
      inEditable: isEditable(event.target),
    });
    if (action === "blockTab") {
      event.preventDefault();
      return;
    }
    // While the cheatsheet is open the dialog handles Escape itself.
    if (action === null || cheatsheet !== null) {
      return;
    }
    event.preventDefault();
    if (action === "help") {
      openCheatsheet();
      return;
    }
    handlers[action]();
  });
}
