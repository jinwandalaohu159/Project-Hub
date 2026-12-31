import { invoke } from "@tauri-apps/api/core";
import type { RepoState } from "../types";
import { createCoalescedRuns } from "../utils/coalescedRuns";
import { useProjectEvents } from "./useProjectEvents";
import { useProjectStore } from "./useProjectStore";

/** The open project's versions and records as last seen. */
let known: { projectId: string; state: string } | null = null;
const run = createCoalescedRuns();

/**
 * Notices versions and records that were added, moved or removed, whoever did it (an agent, a
 * terminal, another git program), and has every view read them again.
 */
export function useRepoState() {
  const { selectedProject, loadBranches } = useProjectStore();
  const { notifyVersionContextChanged } = useProjectEvents();

  /** Compares with what was last seen. The first look at a project only remembers. */
  async function check(): Promise<void> {
    const project = selectedProject.value;
    if (!project || project.missing) return;
    await run(project.id, async () => {
      let state: string;
      try {
        state = JSON.stringify(await invoke<RepoState>("get_repo_state", { repoPath: project.path }));
      } catch {
        // Not readable right now (being set up, or broken, which the views report).
        return;
      }
      if (selectedProject.value?.id !== project.id) return;
      const changed = known?.projectId === project.id && known.state !== state;
      known = { projectId: project.id, state };
      if (!changed) return;
      await loadBranches();
      notifyVersionContextChanged();
    });
  }

  return { check };
}
