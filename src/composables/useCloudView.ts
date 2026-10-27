import { computed, effectScope, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useCloudRepos } from "./useCloudRepos";
import { useI18n } from "./useI18n";
import { errorText } from "../utils/errors";
import { createSharedRequests } from "../utils/sharedRequest";
import { isRename, onRepoRenamed, rekeyRepo } from "../utils/cloudRenames";
import type { CloudBranch, CloudRecordPage, CloudRepo, CloudRepoOverview } from "../types";

/** A repository's versions and records loaded this recently are shown without asking GitHub again. */
const FRESH_MS = 20_000;

interface Versions {
  branches: CloudBranch[];
  count: number;
}

/** The selected repository's versions and the viewed version's records, as on screen. */
const versions = ref<Versions | null>(null);
const records = ref<CloudRecordPage | null>(null);
const viewLoading = ref(false);
const viewError = ref<string | null>(null);
const loadingMore = ref(false);
/** The version being looked at; null: the repository's default one. */
const branch = ref<string | null>(null);

// What has been read this session, so going back to a repository or version shows it at once.
const versionCache = new Map<string, Versions>();
const recordCache = new Map<string, CloudRecordPage>();
const loadedAt = new Map<string, number>();
const once = createSharedRequests();
let viewToken = 0;
let started = false;

const recordKey = (repo: string, name: string) => `${repo}\n${name}`;

// A renamed repository keeps what was read of it, under the new name.
onRepoRenamed((from, to) => {
  rekeyRepo(versionCache, from, to);
  rekeyRepo(recordCache, from, to);
  rekeyRepo(loadedAt, from, to);
});

/** A repository's versions, with the first page of `name`'s records (one request). */
function fetchOverview(repo: CloudRepo, name: string | null) {
  const key = recordKey(repo.full_name, name ?? "");
  return once(`overview\n${key}`, async () => {
    const overview = await invoke<CloudRepoOverview>("cloud_repo_overview", { owner: repo.owner, name: repo.name, branch: name });
    versionCache.set(repo.full_name, { branches: overview.branches, count: overview.branch_count });
    if (name) recordCache.set(key, overview.records);
    loadedAt.set(key, Date.now());
  });
}

function fetchRecords(repo: CloudRepo, name: string) {
  const key = recordKey(repo.full_name, name);
  return once(`records\n${key}`, async () => {
    const page = await invoke<CloudRecordPage>("cloud_records", { owner: repo.owner, name: repo.name, branch: name, after: null });
    recordCache.set(key, page);
    loadedAt.set(key, Date.now());
  });
}

/** What the panel shows of the selected cloud repository: its versions and one version's records. */
export function useCloudView() {
  const { t } = useI18n();
  const { selectedRepo } = useCloudRepos();

  const viewedBranch = computed(() => branch.value ?? selectedRepo.value?.default_branch ?? null);

  function showCached() {
    const repo = selectedRepo.value;
    const name = viewedBranch.value;
    versions.value = repo ? versionCache.get(repo.full_name) ?? null : null;
    records.value = repo && name ? recordCache.get(recordKey(repo.full_name, name)) ?? null : null;
  }

  /** Shows what is known of the selection at once, then asks GitHub unless it was asked just now. */
  async function loadView(force = false) {
    const repo = selectedRepo.value;
    const name = viewedBranch.value;
    showCached();
    viewError.value = null;
    if (!repo) return;
    const key = recordKey(repo.full_name, name ?? "");
    const shown = versions.value && (name === null || records.value);
    if (!force && shown && Date.now() - (loadedAt.get(key) ?? 0) < FRESH_MS) return;

    const token = ++viewToken;
    viewLoading.value = true;
    try {
      // The versions come along with the default version's records; another version only needs its records.
      if (branch.value === null || !versionCache.has(repo.full_name)) await fetchOverview(repo, name);
      else await fetchRecords(repo, name!);
    } catch (error) {
      if (token === viewToken) viewError.value = errorText(error, t);
    } finally {
      if (token === viewToken) {
        viewLoading.value = false;
        showCached();
      }
    }
  }

  // Another repository (or the list arriving with the remembered one) opens at its default version.
  // Kept apart from any component, so it lasts as long as the app.
  if (!started) {
    started = true;
    effectScope(true).run(() => {
      watch(
        () => (selectedRepo.value ? `${selectedRepo.value.full_name}\n${selectedRepo.value.default_branch}` : null),
        (key, previous) => {
          if (key === previous) return;
          // Renamed: the same repository, still at the version being looked at.
          if (isRename(previous?.split("\n")[0], key?.split("\n")[0])) {
            showCached();
            return;
          }
          branch.value = null;
          void loadView();
        },
      );
    });
  }

  function selectBranch(name: string) {
    branch.value = name === selectedRepo.value?.default_branch ? null : name;
    void loadView();
  }

  /** Starts reading a repository the pointer rests on, so selecting it shows it at once. */
  function prefetch(repo: CloudRepo) {
    if (versionCache.has(repo.full_name)) return;
    void fetchOverview(repo, repo.default_branch).catch(() => undefined);
  }

  async function loadMore() {
    const repo = selectedRepo.value;
    const name = viewedBranch.value;
    const page = records.value;
    if (!repo || !name || !page?.next || loadingMore.value) return;
    loadingMore.value = true;
    try {
      const more = await invoke<CloudRecordPage>("cloud_records", { owner: repo.owner, name: repo.name, branch: name, after: page.next });
      const merged = { ...more, head: page.head, commits: [...page.commits, ...more.commits] };
      recordCache.set(recordKey(repo.full_name, name), merged);
      if (repo === selectedRepo.value && name === viewedBranch.value) records.value = merged;
    } catch (error) {
      viewError.value = errorText(error, t);
    } finally {
      loadingMore.value = false;
    }
  }

  /** Another account: nothing read for the previous one is kept. */
  function forgetView() {
    versions.value = null;
    records.value = null;
    viewError.value = null;
    branch.value = null;
    versionCache.clear();
    recordCache.clear();
    loadedAt.clear();
  }

  return {
    versions,
    records,
    viewedBranch,
    viewLoading,
    viewError,
    loadingMore,
    loadView,
    selectBranch,
    prefetch,
    loadMore,
    forgetView,
  };
}
