/**
 * Shares one request between everyone asking for the same thing while it runs: a second caller
 * with the same key waits for the first instead of asking again.
 */
export function createSharedRequests() {
  const running = new Map<string, Promise<void>>();
  return function once(key: string, task: () => Promise<void>): Promise<void> {
    const pending = running.get(key);
    if (pending) return pending;
    const started = task().finally(() => running.delete(key));
    running.set(key, started);
    return started;
  };
}
