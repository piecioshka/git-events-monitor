import type { NotificationSound } from "./api";

export const MIN_INTERVAL = 1;
export const MAX_INTERVAL = 120;

/** macOS system sounds; the names are the same in every language. */
export const NOTIFICATION_SOUNDS: ReadonlyArray<{
  value: NotificationSound;
  label: string;
}> = [
  { value: "basso", label: "Basso" },
  { value: "blow", label: "Blow" },
  { value: "bottle", label: "Bottle" },
  { value: "frog", label: "Frog" },
  { value: "funk", label: "Funk" },
  { value: "glass", label: "Glass" },
  { value: "hero", label: "Hero" },
  { value: "morse", label: "Morse" },
  { value: "ping", label: "Ping" },
  { value: "pop", label: "Pop" },
  { value: "purr", label: "Purr" },
  { value: "sosumi", label: "Sosumi" },
  { value: "submarine", label: "Submarine" },
  { value: "tink", label: "Tink" },
];

/** Whole minutes clamped to 1-120; `null` for anything that is not a whole number. */
export function parseInterval(raw: string): number | null {
  const text = raw.trim();
  if (!/^-?\d+$/.test(text)) {
    return null;
  }
  return Math.min(MAX_INTERVAL, Math.max(MIN_INTERVAL, Number(text)));
}

export function addWorkspaces(
  current: readonly string[],
  added: readonly string[],
): string[] {
  return [...new Set([...current, ...added])];
}

/** Workspaces are always listed by name. */
export function sortWorkspaces(current: readonly string[]): string[] {
  return [...current].sort((a, b) => a.localeCompare(b));
}

export function removeWorkspace(
  current: readonly string[],
  path: string,
): string[] {
  return current.filter((workspace) => workspace !== path);
}

export function ignoreRepo(ignored: readonly string[], path: string): string[] {
  return [...new Set([...ignored, path])];
}

export function restoreRepo(
  ignored: readonly string[],
  path: string,
): string[] {
  return ignored.filter((repo) => repo !== path);
}
