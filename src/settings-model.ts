export const MIN_INTERVAL = 1;
export const MAX_INTERVAL = 120;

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

export function removeWorkspace(
  current: readonly string[],
  path: string,
): string[] {
  return current.filter((workspace) => workspace !== path);
}
