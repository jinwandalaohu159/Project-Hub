import { invoke } from "@tauri-apps/api/core";
import { useProjectStore } from "./useProjectStore";
import { useCloudRepos } from "./useCloudRepos";
import { useCloudMode } from "./useCloudMode";
import { useI18n } from "./useI18n";
import { useToast } from "./useToast";
import type { CloudRepo, Project, VersioningOutcome } from "../types";

export interface NewRepo {
  name: string;
  description: string;
  private: boolean;
  readme: boolean;
}

/** Starting a project from nothing: an empty folder on this computer, or a repository on GitHub. */
export function useNewProject() {
  const { t } = useI18n();
  const toast = useToast();
  const { loadProjects, selectProject } = useProjectStore();
  const { repos, selectRepo } = useCloudRepos();
  const { setMode } = useCloudMode();

  /** Makes `parent/name` (with a README holding `description` when `readme`), adds it as a project
   *  with version management on, and opens it. */
  async function createLocal(parent: string, name: string, description: string, readme: boolean): Promise<Project> {
    const added = await invoke<{ project: Project; versioning: VersioningOutcome }>("create_project", {
      parent,
      name: name.trim(),
      description: description.trim(),
      readme,
    });
    await loadProjects();
    await setMode("local");
    await selectProject(added.project.id);
    toast.success(t("newProjectCreated", { name: added.project.name }), { detail: added.project.path });
    return added.project;
  }

  /** Creates the repository on GitHub and opens it in the cloud view. */
  async function createCloud(repo: NewRepo): Promise<CloudRepo> {
    const created = await invoke<CloudRepo>("cloud_create_repo", { ...repo, name: repo.name.trim() });
    repos.value = [created, ...repos.value.filter((item) => item.id !== created.id)];
    selectRepo(created.full_name);
    await setMode("cloud");
    toast.success(t("newRepoCreated", { name: created.full_name }));
    return created;
  }

  return { createLocal, createCloud };
}
