import { computed, ref, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { usePersistentRef } from "./usePersistentRef";
import { useAccount } from "./useAccount";
import { useI18n } from "./useI18n";
import { errorText } from "../utils/errors";
import { onRepoRenamed } from "../utils/cloudRenames";
import { useUsageRanking } from "./useUsageRanking";
import type { CloudRepo } from "../types";

const repos = ref<CloudRepo[]>([]);
const reposLoading = ref(false);
const reposError = ref<string | null>(null);
/** The fresh list has arrived this session (before that, the saved one may be on screen). */
let fresh = false;
let selectedName: Ref<string | null> | null = null;

// A renamed repository keeps its place in the list.
onRepoRenamed((from, to) => useUsageRanking("cloud-repos").rename(from, to));

/** The GitHub account's repositories and which one is selected. */
export function useCloudRepos() {
  const { t } = useI18n();
  const { account } = useAccount();
  selectedName ??= usePersistentRef<string | null>("cloud-repo", null);
  const selected = selectedName;

  const selectedRepo = computed(() => repos.value.find((repo) => repo.full_name === selected.value) ?? null);

  /** The list as last saved for this account at once, then the fresh one. */
  async function loadRepos() {
    if (reposLoading.value || !account.value) return;
    reposLoading.value = true;
    reposError.value = null;
    try {
      if (repos.value.length === 0) {
        const saved = await invoke<CloudRepo[] | null>("cloud_saved_repos").catch(() => null);
        if (saved && repos.value.length === 0) repos.value = saved;
      }
      repos.value = await invoke<CloudRepo[]>("cloud_list_repos");
      fresh = true;
    } catch (error) {
      reposError.value = errorText(error, t);
    } finally {
      reposLoading.value = false;
    }
  }

  function selectRepo(fullName: string) {
    selected.value = fullName;
  }

  /** Another account: its list and selection start over. */
  function forgetRepos(clearSelection: boolean) {
    fresh = false;
    repos.value = [];
    reposError.value = null;
    if (clearSelection) selected.value = null;
  }

  return {
    repos,
    reposLoading,
    reposError,
    selectedRepo,
    hasFreshList: () => fresh,
    loadRepos,
    selectRepo,
    forgetRepos,
  };
}
