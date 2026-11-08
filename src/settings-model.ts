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

/** Moves a workspace by `offset` places; a move past either end changes nothing. */
export function moveWorkspace(
  current: readonly string[],
  path: string,
  offset: number,
): string[] {
  const from = current.indexOf(path);
  const to = from + offset;
  if (from === -1 || to < 0 || to >= current.length) {
    return [...current];
  }
  const moved = current.filter((workspace) => workspace !== path);
  moved.splice(to, 0, path);
  return moved;
}

export function removeWorkspace(
  current: readonly string[],
  path: string,
): string[] {
  return current.filter((workspace) => workspace !== path);
}
