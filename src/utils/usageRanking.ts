/** How often and how recently something was opened, kept as one score that fades over time. */
export interface UsageEntry {
  score: number;
  /** When the score was last brought up to date (ms since epoch). */
  at: number;
}

export type UsageEntries = Record<string, UsageEntry>;

const DAY_MS = 86_400_000;
const DEFAULT_HALF_LIFE_MS = 7 * DAY_MS;
const DEFAULT_MAX_ENTRIES = 300;

/**
 * Orders a list by use: every opening adds 1 to an item's score and scores halve every half-life,
 * so what is used often now comes first and what was only used long ago sinks back. Items never
 * opened keep their own order, after the rest.
 *
 * Works on the `entries` object it is given (e.g. a reactive, persisted one), so views sorting with
 * it follow every change.
 */
export class UsageRanking {
  constructor(
    private readonly entries: UsageEntries,
    private readonly halfLifeMs = DEFAULT_HALF_LIFE_MS,
    private readonly maxEntries = DEFAULT_MAX_ENTRIES,
  ) {}

  /** Counts one opening of `key`. */
  record(key: string, now = Date.now()): void {
    this.entries[key] = { score: this.score(key, now) + 1, at: now };
    this.trim(now);
  }

  /** `key`'s score at `now`; 0 when never opened. */
  score(key: string, now = Date.now()): number {
    const entry = this.entries[key];
    if (!entry || !Number.isFinite(entry.score) || !Number.isFinite(entry.at)) return 0;
    return entry.score * Math.pow(0.5, Math.max(0, now - entry.at) / this.halfLifeMs);
  }

  /** A copy of `items`, most used first; equal scores keep their order. */
  sort<T>(items: readonly T[], keyOf: (item: T) => string, now = Date.now()): T[] {
    const scores = new Map(items.map((item) => [item, this.score(keyOf(item), now)]));
    return [...items].sort((a, b) => scores.get(b)! - scores.get(a)!);
  }

  forget(key: string): void {
    delete this.entries[key];
  }

  /** The item is now known as `to` (e.g. a renamed repository) and keeps its place. */
  rename(from: string, to: string): void {
    const entry = this.entries[from];
    if (!entry || from === to) return;
    delete this.entries[from];
    this.entries[to] = entry;
  }

  /** Keeps the store small: the least used entries go first. */
  private trim(now: number): void {
    const keys = Object.keys(this.entries);
    if (keys.length <= this.maxEntries) return;
    keys
      .sort((a, b) => this.score(a, now) - this.score(b, now))
      .slice(0, keys.length - this.maxEntries)
      .forEach((key) => this.forget(key));
  }
}
