<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { Github, Lock, Pencil, RefreshCw, Search, X } from "lucide-vue-next";
import Tooltip from "../Tooltip.vue";
import PanelResizer from "../PanelResizer.vue";
import ContextMenu from "../ContextMenu.vue";
import InlineNameInput from "../InlineNameInput.vue";
import { useCloudRepos } from "../../composables/useCloudRepos";
import { useCloudView } from "../../composables/useCloudView";
import { useCloudRename } from "../../composables/useCloudRename";
import { useAccount } from "../../composables/useAccount";
import { useI18n } from "../../composables/useI18n";
import { useUsageRanking } from "../../composables/useUsageRanking";
import { usePersistentRef, clamp } from "../../composables/usePersistentRef";
import { formatRelativeTime } from "../../utils/time";
import type { CloudRepo } from "../../types";

/** The GitHub account's repositories, in place of the local project list. */
const DEFAULT_LIST_HEIGHT = 140;
/** Resting on a repository this long starts reading it. */
const PREFETCH_DELAY_MS = 120;

const { t } = useI18n();
const { account, requestLogin } = useAccount();
const { repos, reposLoading, reposError, selectedRepo, loadRepos, selectRepo } = useCloudRepos();
const { prefetch, loadView } = useCloudView();
const { renameRepo, shownName } = useCloudRename();
const usage = useUsageRanking("cloud-repos");

const query = ref("");
const listRef = ref<HTMLElement | null>(null);
const listHeight = usePersistentRef("cloud-repo-list-height", DEFAULT_LIST_HEIGHT);
const refreshSpins = ref(0);
let prefetchTimer: ReturnType<typeof setTimeout> | null = null;

/** The open repository first, then the most used. */
const shownRepos = computed(() => {
  const needle = query.value.trim().toLowerCase();
  const selected = selectedRepo.value?.full_name;
  const matching = repos.value.filter(
    (repo) =>
      !needle || repo.full_name.toLowerCase().includes(needle) || (repo.description ?? "").toLowerCase().includes(needle),
  );
  return usage
    .sort(matching, (repo) => repo.full_name)
    .sort((a, b) => Number(b.full_name === selected) - Number(a.full_name === selected));
});

function openRepo(repo: CloudRepo) {
  if (repo.full_name !== selectedRepo.value?.full_name) usage.record(repo.full_name);
  selectRepo(repo.full_name);
}

watch(
  () => selectedRepo.value?.full_name,
  async () => {
    await nextTick();
    listRef.value?.scrollTo({ top: 0, behavior: "smooth" });
  },
);

/** Other people's repositories show whose they are. */
function label(repo: CloudRepo) {
  const name = shownName(repo) ?? repo.name;
  return repo.owner === account.value?.login ? name : `${repo.owner}/${name}`;
}

// Renaming: double-click the name, or "Rename" in the right-click menu; GitHub is asked after a confirmation.
const renaming = ref<string | null>(null);
const menu = ref<{ x: number; y: number; repo: CloudRepo } | null>(null);

function startRename(repo: CloudRepo) {
  menu.value = null;
  renaming.value = repo.full_name;
}

function commitRename(repo: CloudRepo, name: string) {
  renaming.value = null;
  void renameRepo(repo, name);
}

function hover(repo: CloudRepo) {
  if (prefetchTimer) clearTimeout(prefetchTimer);
  prefetchTimer = setTimeout(() => prefetch(repo), PREFETCH_DELAY_MS);
}

function leave() {
  if (prefetchTimer) clearTimeout(prefetchTimer);
  prefetchTimer = null;
}

/** The list and the selected repository, both fresh from GitHub. */
function reload() {
  refreshSpins.value++;
  void loadRepos();
  void loadView(true);
}

function onResize(dy: number) {
  listHeight.value = clamp(listHeight.value + dy, 52, 480);
}
</script>

<template>
  <div v-if="!account" class="flex flex-col items-center px-6 py-6 text-center">
    <Github :size="22" class="text-muted" />
    <span class="mt-2 font-serif text-[18px] font-semibold text-ink leading-tight">{{ t('cloudSignInTitle') }}</span>
    <p class="mt-2 text-xs leading-5 text-muted">{{ t('cloudSignInBody') }}</p>
    <button class="btn btn-primary btn-sm mt-3" @click="requestLogin()">{{ t('cloudSignIn') }}</button>
  </div>
  <div v-else-if="repos.length === 0 && reposLoading" class="py-4 text-center text-xs text-muted">{{ t('loading') }}</div>
  <div v-else-if="repos.length === 0 && reposError" class="flex flex-col items-center px-6 py-5 text-center">
    <span class="font-serif text-[17px] font-semibold text-error leading-tight">{{ t('cloudLoadReposFailed') }}</span>
    <p class="mt-1.5 text-xs text-muted break-all">{{ reposError }}</p>
    <button class="btn btn-ghost btn-sm mt-2" @click="reload">{{ t('cloudRetry') }}</button>
  </div>
  <div v-else-if="repos.length === 0" class="flex flex-col items-center py-6">
    <span class="font-serif text-[20px] font-semibold text-muted leading-tight">{{ t('noRepos') }}</span>
  </div>
  <template v-else>
    <div class="px-5 py-1.5 border-b border-border-subtle flex items-center gap-1.5">
      <div class="relative flex-1 min-w-0">
        <Search :size="14" class="absolute left-3 top-1/2 -translate-y-1/2 text-muted pointer-events-none" />
        <input
          v-model="query"
          class="w-full h-8 pl-8 pr-8 text-xs bg-canvas border border-border rounded-md text-ink placeholder-text-muted focus:outline-none focus:border-primary focus:ring-1 focus:ring-primary/30 transition-colors"
          :placeholder="t('searchRepos')"
        />
        <button
          v-if="query"
          class="absolute right-2 top-1/2 -translate-y-1/2 w-5 h-5 flex items-center justify-center rounded text-muted hover:text-ink hover:bg-surface-raised transition-colors"
          @click="query = ''"
        >
          <X :size="13" />
        </button>
      </div>
      <Tooltip :text="reposError ?? t('cloudRefresh')" position="bottom">
        <button
          class="w-8 h-8 shrink-0 flex items-center justify-center rounded-md hover:bg-surface-raised transition-colors"
          :class="reposError ? 'text-error' : 'text-muted hover:text-ink'"
          @click="reload"
        >
          <RefreshCw :key="refreshSpins" :size="14" :class="reposLoading ? 'spin' : refreshSpins > 0 ? 'spin-once' : ''" />
        </button>
      </Tooltip>
    </div>
    <div ref="listRef" class="overflow-y-auto pt-[2.5px] pb-1" :style="{ height: `${listHeight}px` }">
      <div v-if="shownRepos.length === 0" class="flex flex-col items-center justify-center py-4 px-4">
        <span class="font-serif text-[17px] font-semibold text-muted">{{ t('noRepoMatches') }}</span>
      </div>
      <TransitionGroup name="list" tag="div" class="relative">
        <div
          v-for="repo in shownRepos"
          :key="repo.id"
          class="ml-4 mr-4 px-3 py-1.5 cursor-pointer rounded-md transition-colors"
          :class="selectedRepo?.full_name === repo.full_name ? 'bg-surface-raised' : 'hover:bg-surface-raised'"
          @click="openRepo(repo)"
          @mouseenter="hover(repo)"
          @mouseleave="leave"
          @contextmenu.prevent="menu = { x: $event.clientX, y: $event.clientY, repo }"
        >
          <div class="flex items-center gap-1.5 min-w-0">
            <Lock v-if="repo.private" :size="12" class="shrink-0 text-muted" :aria-label="t('cloudPrivate')" />
            <InlineNameInput
              v-if="renaming === repo.full_name"
              :value="repo.name"
              @submit="commitRename(repo, $event)"
              @cancel="renaming = null"
            />
            <span
              v-else
              class="text-sm truncate"
              :class="selectedRepo?.full_name === repo.full_name ? 'text-ink font-medium' : 'text-muted'"
              @dblclick.stop="startRename(repo)"
            >{{ label(repo) }}</span>
            <span v-if="repo.fork" class="repo-tag">{{ t('cloudFork') }}</span>
            <span v-if="repo.archived" class="repo-tag">{{ t('cloudArchived') }}</span>
            <span class="ml-auto shrink-0 text-[11px] text-muted">{{ formatRelativeTime(repo.pushed_at, t) }}</span>
          </div>
          <div class="text-xs text-muted truncate mt-0.5">{{ repo.description ?? t(repo.private ? 'cloudPrivateRepo' : 'cloudPublicRepo') }}</div>
        </div>
      </TransitionGroup>
    </div>
    <PanelResizer direction="vertical" @resize="onResize" @reset="listHeight = DEFAULT_LIST_HEIGHT" />
    <ContextMenu :at="menu" @close="menu = null">
      <button v-if="menu" class="menu-item" @click="startRename(menu.repo)">
        <Pencil :size="14" class="text-muted" />{{ t('rename') }}
      </button>
    </ContextMenu>
  </template>
</template>

<style scoped>
.repo-tag {
  flex: none;
  border-radius: 4px;
  background: var(--color-surface-overlay);
  padding: 0 5px;
  color: var(--color-muted);
  font-size: 10.5px;
  line-height: 16px;
}
</style>
