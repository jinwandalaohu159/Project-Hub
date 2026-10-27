import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useCloudMode } from "./useCloudMode";
import { useProjectStore } from "./useProjectStore";
import { onRepoRenamed } from "../utils/cloudRenames";
import type { CloudRepo, Project, VersioningOutcome } from "../types";

/** The local project of each cloud repository that has one, by lower-case `owner/name`. */
const localLinks = ref<Record<string, string>>({});

// Renaming a repository points its local project at the new address (see cloud_import::rename_repo).
onRepoRenamed((from, to) => {
  const { [from.toLowerCase()]: project, ...others } = localLinks.value;
  if (project) localLinks.value = { ...others, [to.toLowerCase()]: project };
});

/** Bringing cloud repositories to this computer as local projects, and going to the ones that are. */
export function useCloudImport() {
  const { setMode } = useCloudMode();
  const { loadProjects, selectProject } = useProjectStore();

  async function loadLocalLinks() {
    localLinks.value = await invoke<Record<string, string>>("cloud_local_links").catch(() => localLinks.value);
  }

  function localProjectOf(repo: CloudRepo): string | null {
    return localLinks.value[repo.full_name.toLowerCase()] ?? null;
  }

  /** Copies `repo` with all its records into `parent/folder` and adds it as a local project. */
  async function importRepo(repo: CloudRepo, parent: string, folder: string): Promise<Project> {
    const added = await invoke<{ project: Project; versioning: VersioningOutcome }>("import_cloud_repo", {
      owner: repo.owner,
      name: repo.name,
      parent,
      folder,
    });
    localLinks.value = { ...localLinks.value, [repo.full_name.toLowerCase()]: added.project.id };
    await loadProjects();
    return added.project;
  }

  /** Leaves the cloud for the local project. */
  async function openLocal(projectId: string) {
    await setMode("local");
    await selectProject(projectId);
  }

  return { loadLocalLinks, localProjectOf, importRepo, openLocal };
}
