import { onBeforeUnmount, watch } from "vue";
import { createCoalescedRuns } from "../utils/coalescedRuns";
import { useProjectEvents } from "./useProjectEvents";

interface WatcherOptions {
  /** Re-reads the visible part of the tree. */
  refresh: () => Promise<void>;
  /** True while something (a drag) must not be disturbed by a refresh. */
  isBusy: () => boolean;
}

/** Keeps the file tree in step with the disk: it refreshes when told that files changed (see useDiskWatch). */
export function useFileTreeWatcher(options: WatcherOptions) {
  const { diskChangeToken } = useProjectEvents();
  const run = createCoalescedRuns();
  let refreshTimer: ReturnType<typeof setTimeout> | null = null;
  let suppressRefreshUntil = 0;

  function cancelScheduled() {
    if (refreshTimer) clearTimeout(refreshTimer);
    refreshTimer = null;
  }

  /** `force` ignores a running suppression (see `suppressFor`), e.g. for a manual refresh. */
  async function refreshNow(force = false) {
    if (options.isBusy()) return;
    if (!force && Date.now() < suppressRefreshUntil) return;
    await run("tree", options.refresh);
  }

  /** After `delay`, or once a suppression is over: a change reported meanwhile is only put off. */
  function scheduleRefresh(delay = 150) {
    cancelScheduled();
    refreshTimer = setTimeout(() => {
      refreshTimer = null;
      void refreshNow();
    }, Math.max(delay, suppressRefreshUntil - Date.now()));
  }

  /** Holds off automatic refreshes, e.g. while the tree already shows a move the disk may lag on. */
  function suppressFor(ms: number) {
    suppressRefreshUntil = Date.now() + ms;
  }

  watch(diskChangeToken, () => scheduleRefresh(0));

  onBeforeUnmount(cancelScheduled);

  return { refreshNow, scheduleRefresh, suppressFor };
}
