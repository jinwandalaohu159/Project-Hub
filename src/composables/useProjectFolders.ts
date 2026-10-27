import { reactive } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Project, RelocatedProject } from "../types";
import { useProjectStore } from "./useProjectStore";
import { useFileStore } from "./useFileStore";
import { useProjectEvents } from "./useProjectEvents";
import { useI18n } from "./useI18n";
import { useToast } from "./useToast";
import { errorText } from "../utils/errors";

/** The name shown while a project's folder is being renamed, by project id. */
const pendingNames = reactive(new Map<string, string>());
let followingMove: Promise<void> | null = null;

/**
 * Where each project's folder is. A project is bound to the marker inside its folder; its path is
 * only where the folder was last. So the folder can be renamed here, renamed or moved outside the
 * app (it is found again by the marker), or, when it went too far for that, pointed at by hand.
 */
export function useProjectFolders() {
  const { t } = useI18n();
  const toast = useToast();
  const { notifyVersionContextChanged } = useProjectEvents();
  const { projects, selectedProjectId, selectedProject, loadProjects, loadBranches } = useProjectStore();

  /** The selected project's folder has a new path: the panels read it from there (the file tree
   *  follows on its own and keeps what was open, see FileTree). */
  async function afterSelectedMoved() {
    await loadBranches();
    notifyVersionContextChanged();
  }

  /**
   * Re-finds projects whose folder was renamed or moved next to its old place. `refresh`: list the
   * projects again even when none moved, so a folder gone for good shows as missing.
   */
  async function autoRelocate(options: { refresh?: boolean } = {}) {
    try {
      const relocated = await invoke<RelocatedProject[]>("auto_relocate_projects");
      if (relocated.length === 0) {
        if (options.refresh) await loadProjects();
        return;
      }
      await loadProjects();
      for (const item of relocated) {
        toast.info(t("projectAutoRelocated", { name: item.name }), { detail: item.new_path });
      }
      if (relocated.some((item) => item.id === selectedProjectId.value)) {
        await afterSelectedMoved();
      }
    } catch {
      // A failed scan just leaves projects marked as missing.
    }
  }

  /** The open project's folder is gone from its place: find it again, or show it as missing. */
  function followMovedFolder() {
    followingMove ??= autoRelocate({ refresh: true }).finally(() => (followingMove = null));
    return followingMove;
  }

  /** Renames the project's folder; records, versions and the cloud link stay as they are. The new
   *  name shows at once. */
  async function renameProject(id: string, name: string): Promise<boolean> {
    pendingNames.set(id, name);
    try {
      await invoke<Project>("rename_project", { id, name });
      await loadProjects();
      if (id === selectedProjectId.value) await afterSelectedMoved();
      return true;
    } catch (error) {
      toast.error(t("renameProjectFailed"), { detail: errorText(error, t) });
      return false;
    } finally {
      pendingNames.delete(id);
    }
  }

  function shownName(project: Project): string {
    return pendingNames.get(project.id) ?? project.name;
  }

  /** A missing project pointed at the folder the user picks. */
  async function relocateProject(id: string) {
    const project = projects.value.find((p) => p.id === id);
    const selected = await open({ directory: true, multiple: false, title: t("relocateProjectTitle", { name: project?.name ?? "" }) });
    if (!selected) return false;
    try {
      const updated = await invoke<Project>("relocate_project", { id, path: selected });
      await loadProjects();
      toast.success(t("projectRelocated", { name: updated.name }));
      if (id === selectedProjectId.value) await reloadSelected();
      return true;
    } catch (error) {
      toast.error(errorText(error, t));
      return false;
    }
  }

  async function reloadSelected() {
    const project = selectedProject.value;
    const { loadFileTree, clearSelection } = useFileStore();
    clearSelection();
    await loadBranches();
    await loadFileTree(project && !project.missing ? project : null);
    notifyVersionContextChanged();
  }

  return { autoRelocate, followMovedFolder, renameProject, shownName, relocateProject };
}
