<script setup lang="ts">
import { computed, ref } from "vue";
import { Eye, Search } from "lucide-vue-next";
import PanelResizer from "../PanelResizer.vue";
import { useCloudRepos } from "../../composables/useCloudRepos";
import { useCloudView } from "../../composables/useCloudView";
import { useI18n } from "../../composables/useI18n";
import { usePersistentRef, clamp } from "../../composables/usePersistentRef";
import { formatRelativeTime } from "../../utils/time";

/** A cloud repository's versions; choosing one shows its records and files (nothing changes on GitHub). */
const DEFAULT_LIST_HEIGHT = 96;

const { t } = useI18n();
const { selectedRepo } = useCloudRepos();
const { versions, viewedBranch, selectBranch } = useCloudView();

const query = ref("");
const listHeight = usePersistentRef("cloud-branch-list-height", DEFAULT_LIST_HEIGHT);

const shown = computed(() => {
  const needle = query.value.trim().toLowerCase();
  const fallback = selectedRepo.value?.default_branch;
  return (versions.value?.branches ?? [])
    .filter((branch) => !needle || branch.name.toLowerCase().includes(needle) || (branch.last_commit_message ?? "").toLowerCase().includes(needle))
    .sort((a, b) => Number(b.name === fallback) - Number(a.name === fallback));
});

function onResize(dy: number) {
  listHeight.value = clamp(listHeight.value + dy, 44, 420);
}
</script>

<template>
  <div class="shrink-0 pl-5 pr-5 pt-2 pb-1.5 border-b border-border">
    <h3 class="mb-1.5 text-xs font-semibold text-muted uppercase tracking-wider">{{ t('branches') }}</h3>
    <div class="relative">
      <Search :size="14" class="absolute left-3 top-1/2 -translate-y-1/2 text-muted pointer-events-none" />
      <input
        v-model="query"
        class="w-full h-8 pl-8 pr-3 text-xs bg-canvas border border-border rounded-md text-ink placeholder-text-muted focus:outline-none focus:border-primary focus:ring-1 focus:ring-primary/30 transition-colors"
        :placeholder="t('searchVersions')"
      />
    </div>
  </div>

  <div class="shrink-0 overflow-y-auto border-b border-border-subtle/70" :style="{ height: `${listHeight}px` }">
    <div v-if="versions && shown.length === 0" class="flex flex-col items-center justify-center py-4">
      <span class="font-serif text-[17px] font-semibold text-muted">
        {{ versions.branches.length === 0 ? t('noBranches') : t('noVersionMatches') }}
      </span>
    </div>
    <TransitionGroup :key="selectedRepo?.full_name ?? ''" name="list" tag="div" class="relative swap-in">
      <div
        v-for="branch in shown"
        :key="branch.name"
        class="group pl-5 pr-5 py-2 cursor-pointer border-b border-border-subtle/70 transition-colors"
        :class="branch.name === viewedBranch ? 'bg-surface-raised' : 'hover:bg-surface-raised'"
        @click="selectBranch(branch.name)"
      >
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <div class="flex items-center gap-2 min-w-0">
              <span v-if="branch.name === viewedBranch" class="w-2 h-2 rounded-full bg-primary shrink-0"></span>
              <span class="text-sm truncate" :class="branch.name === viewedBranch ? 'text-primary font-medium' : 'text-ink'">{{ branch.name }}</span>
              <span v-if="branch.name === selectedRepo?.default_branch" class="shrink-0 rounded bg-surface-overlay px-1.5 text-[10.5px] leading-4 text-muted">
                {{ t('cloudDefaultBranch') }}
              </span>
            </div>
            <div class="text-xs text-muted truncate mt-1" :class="branch.name === viewedBranch ? 'ml-4' : ''">
              {{ branch.last_commit_message || t('unknown') }}
            </div>
            <div v-if="branch.last_commit_time" class="text-xs text-muted mt-0.5" :class="branch.name === viewedBranch ? 'ml-4' : ''">
              {{ formatRelativeTime(branch.last_commit_time, t) }}
            </div>
          </div>
          <span
            v-if="branch.name === viewedBranch"
            class="shrink-0 inline-flex items-center gap-1 text-xs text-primary px-2 py-1 rounded-md bg-primary/10"
          >
            <Eye :size="13" />{{ t('cloudViewing') }}
          </span>
          <span v-else class="shrink-0 text-xs text-muted opacity-0 group-hover:opacity-100 transition-opacity">{{ t('cloudView') }}</span>
        </div>
      </div>
    </TransitionGroup>
  </div>
  <PanelResizer direction="vertical" @resize="onResize" @reset="listHeight = DEFAULT_LIST_HEIGHT" />
</template>
