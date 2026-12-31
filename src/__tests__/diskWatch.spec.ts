import { flushPromises } from "@vue/test-utils";
import { ref } from "vue";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

let repoState = "before";
const invoke = vi.fn(async (command: string, _args?: unknown): Promise<unknown> => (command === "get_repo_state" ? repoState : undefined));
vi.mock("@tauri-apps/api/core", () => ({ invoke: (command: string, args: unknown) => invoke(command, args) }));

type Change = { path: string; files: boolean; records: boolean };
let emit: ((path: string, what?: Partial<Change>) => void) | null = null;
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (_event: string, handler: (event: { payload: Change }) => void) => {
    emit = (path, what = { files: true }) => handler({ payload: { path, files: false, records: false, ...what } });
    return () => (emit = null);
  },
}));

let folderExists = true;
vi.mock("@tauri-apps/plugin-fs", () => ({ exists: async () => folderExists }));

const selectedProject = ref<{ id: string; path: string; missing: boolean } | null>(null);
const loadBranches = vi.fn(async () => undefined);
const followMovedFolder = vi.fn(async () => undefined);
vi.mock("../composables/useProjectStore", () => ({ useProjectStore: () => ({ selectedProject, loadBranches }) }));
vi.mock("../composables/useProjectFolders", () => ({ useProjectFolders: () => ({ followMovedFolder }) }));

import { useDiskWatch } from "../composables/useDiskWatch";
import { useProjectEvents } from "../composables/useProjectEvents";

const project = (path: string) => ({ id: path, path, missing: false });
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

describe("following the open project on disk", () => {
  const { diskChangeToken, workingTreeRefreshToken, commitLogRefreshToken } = useProjectEvents();
  const diskWatch = useDiskWatch();

  beforeEach(async () => {
    invoke.mockClear();
    followMovedFolder.mockClear();
    loadBranches.mockClear();
    folderExists = true;
    selectedProject.value = project("/work/a");
    await diskWatch.start();
    await flushPromises();
  });

  afterEach(async () => {
    diskWatch.stop();
    await flushPromises();
  });

  it("watches the open project and tells the views when its files change", async () => {
    expect(calls("watch_worktree")).toEqual([{ path: "/work/a" }]);
    expect(diskWatch.watching.value).toBe(true);

    const before = diskChangeToken.value;
    const workingTreeBefore = workingTreeRefreshToken.value;
    emit?.("/work/other");
    await flushPromises();
    expect(diskChangeToken.value).toBe(before);
    emit?.("/work/a");
    await flushPromises();
    expect(diskChangeToken.value).toBe(before + 1);
    expect(workingTreeRefreshToken.value).toBe(workingTreeBefore + 1);
  });

  it("asks the app in order during a quick switch, and stops with the app", async () => {
    let finishB!: () => void;
    invoke.mockImplementation((command, args) =>
      command === "watch_worktree" && (args as { path: string }).path === "/work/b"
        ? new Promise((resolve) => (finishB = () => resolve(undefined)))
        : Promise.resolve(repoState),
    );
    selectedProject.value = project("/work/b");
    await flushPromises();
    selectedProject.value = project("/work/c");
    await flushPromises();
    // c waits for b's request, so the app ends up watching c.
    expect(calls("watch_worktree")).toEqual([{ path: "/work/a" }, { path: "/work/b" }]);
    finishB();
    await flushPromises();
    expect(calls("watch_worktree")).toEqual([{ path: "/work/a" }, { path: "/work/b" }, { path: "/work/c" }]);

    const before = diskChangeToken.value;
    emit?.("/work/b");
    await flushPromises();
    expect(diskChangeToken.value).toBe(before);
    emit?.("/work/c");
    await flushPromises();
    expect(diskChangeToken.value).toBe(before + 1);

    diskWatch.stop();
    await flushPromises();
    expect(calls("unwatch_worktree")).toEqual([{ path: "/work/c" }]);
    expect(diskWatch.watching.value).toBe(false);
  });

  // Guards: a version deleted or a record saved in a terminal staying on screen until a manual refresh.
  it("reads versions and records again when they changed elsewhere, and only then", async () => {
    const before = commitLogRefreshToken.value;
    emit?.("/work/a", { records: true });
    await flushPromises();
    expect(loadBranches).not.toHaveBeenCalled();

    repoState = "a version was deleted";
    emit?.("/work/a", { records: true });
    await flushPromises();
    expect(loadBranches).toHaveBeenCalledTimes(1);
    expect(commitLogRefreshToken.value).toBe(before + 1);

    // Another project looks different without anything having changed.
    repoState = "another project";
    selectedProject.value = project("/work/b");
    await flushPromises();
    expect(loadBranches).toHaveBeenCalledTimes(1);
  });

  // Guards: nothing updating any more where changes are not reported (network drives, a full queue).
  it("looks on its own from time to time", async () => {
    vi.useFakeTimers();
    try {
      diskWatch.stop();
      await diskWatch.start();
      const before = diskChangeToken.value;
      await vi.advanceTimersByTimeAsync(31_000);
      expect(diskChangeToken.value).toBeGreaterThan(before);
    } finally {
      vi.useRealTimers();
    }
  });

  it("looks again when the window comes back", async () => {
    const before = diskChangeToken.value;
    window.dispatchEvent(new Event("focus"));
    await flushPromises();
    expect(diskChangeToken.value).toBe(before + 1);
  });

  it("finds the project again when its folder was renamed, instead of telling the views", async () => {
    folderExists = false;
    const before = diskChangeToken.value;
    window.dispatchEvent(new Event("focus"));
    await flushPromises();
    expect(followMovedFolder).toHaveBeenCalledTimes(1);
    expect(diskChangeToken.value).toBe(before);
  });

  it("reports not watching where the app cannot watch", async () => {
    invoke.mockImplementation(async (command) => {
      if (command === "watch_worktree") throw new Error("unavailable");
      return repoState;
    });
    selectedProject.value = project("/work/d");
    await flushPromises();
    expect(diskWatch.watching.value).toBe(false);
  });
});
