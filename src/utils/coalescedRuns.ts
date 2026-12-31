interface Entry {
  task: () => Promise<void>;
  again: boolean;
  running: Promise<void>;
}

/**
 * Runs a reload at most once at a time per key. Asks that arrive while it runs share one more run
 * after it, so everyone who waits sees the state as of their ask, and a burst of changes to a big
 * project never piles up reloads. Different keys (projects) do not wait for each other.
 */
export function createCoalescedRuns() {
  const entries = new Map<string, Entry>();

  async function drain(key: string, entry: Entry) {
    try {
      do {
        entry.again = false;
        await entry.task();
      } while (entry.again);
    } finally {
      entries.delete(key);
    }
  }

  return function run(key: string, task: () => Promise<void>): Promise<void> {
    const current = entries.get(key);
    if (current) {
      current.task = task;
      current.again = true;
      return current.running;
    }
    const entry: Entry = { task, again: false, running: Promise.resolve() };
    entries.set(key, entry);
    entry.running = drain(key, entry);
    return entry.running;
  };
}
