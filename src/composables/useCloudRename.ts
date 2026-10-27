import { reactive } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useCloudRepos } from "./useCloudRepos";
import { useConfirm } from "./useConfirm";
import { useI18n } from "./useI18n";
import { useToast } from "./useToast";
import { errorText } from "../utils/errors";
import { noteRename } from "../utils/cloudRenames";
import type { CloudRepo } from "../types";

/** GitHub accepts these as they are; anything else it would quietly turn into "-". */
const REPO_NAME = /^[A-Za-z0-9._-]{1,100}$/;

/** The name shown while GitHub renames, by the repository's old `owner/name`. */
const pendingNames = reactive(new Map<string, string>());

/**
 * Renaming a repository on GitHub, after the user confirms. The new name shows at once; the views
 * keep what they have of it (see utils/cloudRenames), and its local projects keep syncing under
 * the new address.
 */
export function useCloudRename() {
  const { t } = useI18n();
  const toast = useToast();
  const { confirm } = useConfirm();
  const { repos, selectedRepo, selectRepo } = useCloudRepos();

  function shownName(repo: CloudRepo): string | null {
    return pendingNames.get(repo.full_name) ?? null;
  }

  async function renameRepo(repo: CloudRepo, name: string) {
    if (name === repo.name) return;
    if (!REPO_NAME.test(name) || name === "." || name === "..") {
      toast.error(t("cloudRenameFailed"), { detail: t("errorRepoNameInvalid") });
      return;
    }
    const ok = await confirm({
      title: t("cloudRenameTitle"),
      message: t("cloudRenameConfirm", { from: repo.name, to: name }),
      confirmText: t("rename"),
    });
    if (!ok) return;

    pendingNames.set(repo.full_name, name);
    try {
      const { repo: renamed } = await invoke<{ repo: CloudRepo }>("cloud_rename_repo", {
        owner: repo.owner,
        name: repo.name,
        newName: name,
      });
      // Before the list changes, so every view already has its data under the new name.
      noteRename(repo.full_name, renamed.full_name);
      const wasSelected = selectedRepo.value?.full_name === repo.full_name;
      repos.value = repos.value.map((item) => (item.full_name === repo.full_name ? renamed : item));
      if (wasSelected) selectRepo(renamed.full_name);
    } catch (error) {
      toast.error(t("cloudRenameFailed"), { detail: errorText(error, t) });
    } finally {
      pendingNames.delete(repo.full_name);
    }
  }

  return { renameRepo, shownName };
}
