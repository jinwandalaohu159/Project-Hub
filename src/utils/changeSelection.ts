/** What a save sends to pick changes: everything (nothing to send), only some, or all but some. */
export type SaveRequest = { only: string[] } | { except: string[] } | null;

/**
 * Which unsaved changes the next save records. Either everything but the unticked paths, or nothing
 * but the ticked ones: "all but" keeps changes the list does not show (a long list is cut short,
 * new changes appear) in the save, while after "untick all" only what is ticked again is saved.
 */
export class ChangeSelection {
  private everything = true;
  /** Unticked paths while `everything`, ticked ones otherwise. */
  private readonly marked = new Set<string>();

  isPicked(path: string): boolean {
    return this.everything !== this.marked.has(path);
  }

  toggle(path: string): void {
    if (this.marked.has(path)) this.marked.delete(path);
    else this.marked.add(path);
  }

  /** Ticks every change, or none. */
  pickAll(picked: boolean): void {
    this.everything = picked;
    this.marked.clear();
  }

  /** How many of the `total` changes are picked; `listed` are the ones shown. */
  count(listed: readonly string[], total: number): number {
    const marked = listed.filter((path) => this.marked.has(path)).length;
    return this.everything ? total - marked : marked;
  }

  /** Forgets paths that are no longer listed (saved or undone meanwhile). */
  keepListed(listed: readonly string[]): void {
    const present = new Set(listed);
    for (const path of [...this.marked]) {
      if (!present.has(path)) this.marked.delete(path);
    }
  }

  request(): SaveRequest {
    if (!this.everything) return { only: [...this.marked] };
    return this.marked.size > 0 ? { except: [...this.marked] } : null;
  }
}
