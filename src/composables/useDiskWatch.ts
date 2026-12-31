import { effectScope, ref, watch, type EffectScope } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useProjectStore } from "./useProjectStore";
import { useProjectFolders } from "./useProjectFolders";
import { useProjectEvents } from "./useProjectEvents";
import { useRepoState } from "./useRepoState";
import type { WorktreeChange } from "../types";

/** How often the app looks on its own: rarely while it is told of changes, as a safety net. */
const LOOK_WATCHED_MS = 30000;
const LOOK_UNWATCHED_MS = 5000;

/** Whether the app is watching the open project; without it, it looks again more often. */
const watching = ref(false);
/** The folder asked for last, and the one the app watches now. */
let wanted: string | null = null;
let active: string | null = null;
/** Requests to the app, one after another, so a quick switch cannot arrive out of order. */
let requests: Promise<void> = Promise.resolve();
let started = false;
let scope: EffectScope | null = null;
let unlisten: UnlistenFn | null = null;
let lookTimer: ReturnType<typeof setInterval> | null = null;

/**
 * Keeps the window in step with the open project on disk, the one place that does: the app watches
 * the folder (src-tauri/src/worktree.rs) and reports each burst of changes once, and returning to
 * the window or some time passing looks again. Changed files reach the views through
 * `notifyDiskChanged`, changed versions and records through `useRepoState`; no view polls.
 */
export function useDiskWatch() {
  const { selectedProject } = useProjectStore();
  const { followMovedFolder } = useProjectFolders();
  const { notifyDiskChanged } = useProjectEvents();
  const { check: checkRecords } = useRepoState();

  function follow(path: string | null) {
    wanted = path;
    watching.value = false;
    requests = requests.then(async () => {
      // Switched again meanwhile: only the last folder is worth watching.
      if (wanted !== path) return;
      try {
        if (path) {
          // The app drops the previous watch itself.
          active = null;
          await invoke("watch_worktree", { path });
          active = path;
        } else if (active) {
          const previous = active;
          active = null;
          await invoke("unwatch_worktree", { path: previous });
        }
      } catch {
        // Not watchable here: looking every few seconds has to do.
      }
      if (wanted === path) watching.value = active !== null;
    });
  }

  /** Something changed on disk; when it is the folder itself that went (renamed, moved), the
   *  project is found again first instead of every view failing to read it. */
  async function changed(what: { files: boolean; records: boolean }) {
    const project = selectedProject.value;
    if (project && !project.missing) {
      const { exists } = await import("@tauri-apps/plugin-fs");
      if (!(await exists(project.path).catch(() => true))) {
        await followMovedFolder();
        return;
      }
    }
    if (what.files) notifyDiskChanged();
    if (what.records) await checkRecords();
  }

  function look() {
    if (wanted && document.visibilityState === "visible") void changed({ files: true, records: true });
  }

  function lookEvery(ms: number) {
    if (lookTimer) clearInterval(lookTimer);
    lookTimer = setInterval(look, ms);
  }

  async function start() {
    if (started) return;
    started = true;
    const stopListening = await listen<WorktreeChange>("worktree-changed", (event) => {
      if (event.payload.path === active) void changed(event.payload);
    });
    if (!started) {
      stopListening();
      return;
    }
    unlisten = stopListening;
    scope = effectScope(true);
    scope.run(() => {
      watch(
        () => (selectedProject.value && !selectedProject.value.missing ? selectedProject.value.path : null),
        follow,
        { immediate: true },
      );
      // Remembers how a project just opened looks, to tell later changes from it.
      watch(selectedProject, () => void checkRecords(), { immediate: true });
      watch(watching, (on) => lookEvery(on ? LOOK_WATCHED_MS : LOOK_UNWATCHED_MS), { immediate: true });
    });
    window.addEventListener("focus", look);
    document.addEventListener("visibilitychange", look);
  }

  function stop() {
    if (!started) return;
    started = false;
    scope?.stop();
    scope = null;
    unlisten?.();
    unlisten = null;
    if (lookTimer) clearInterval(lookTimer);
    lookTimer = null;
    window.removeEventListener("focus", look);
    document.removeEventListener("visibilitychange", look);
    follow(null);
  }

  return { watching, start, stop };
}
