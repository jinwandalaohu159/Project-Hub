/**
 * Repositories renamed this session (old `owner/name` → new). Whatever keeps something per
 * repository listens with `onRepoRenamed` and carries it over to the new name, so a rename shows
 * as just the name changing.
 */
const renamed = new Map<string, string>();
const listeners: Array<(from: string, to: string) => void> = [];

export function onRepoRenamed(listener: (from: string, to: string) => void) {
  listeners.push(listener);
}

export function noteRename(from: string, to: string) {
  renamed.set(from, to);
  for (const listener of listeners) listener(from, to);
}

/** Whether the selection went from `from` to `to` because of a rename. */
export function isRename(from: string | null | undefined, to: string | null | undefined): boolean {
  return !!from && !!to && renamed.get(from) === to;
}

/** Moves the entries of `map` kept for repository `from` (keyed by it, or by it then "\n" or "@") to `to`. */
export function rekeyRepo<T>(map: Map<string, T>, from: string, to: string) {
  for (const [key, value] of [...map]) {
    const rest = key === from ? "" : key.startsWith(`${from}\n`) || key.startsWith(`${from}@`) ? key.slice(from.length) : null;
    if (rest === null) continue;
    map.delete(key);
    map.set(to + rest, value);
  }
}
