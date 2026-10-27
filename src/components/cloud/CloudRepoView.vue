<script setup lang="ts">
import { computed } from "vue";
import CloudRepoHeader from "./CloudRepoHeader.vue";
import CloudBranchList from "./CloudBranchList.vue";
import CloudRecordList from "./CloudRecordList.vue";
import { useCloudRepos } from "../../composables/useCloudRepos";
import { useCloudView } from "../../composables/useCloudView";
import { useAccount } from "../../composables/useAccount";
import { useI18n } from "../../composables/useI18n";

/** The selected cloud repository: the version on screen, its versions and its records. */
const { t } = useI18n();
const { account } = useAccount();
const { repos, selectedRepo } = useCloudRepos();
const { versions, records, viewLoading, viewError, loadView } = useCloudView();

/** Nothing of the selection is known yet: no cached data to show while it loads. */
const firstLoad = computed(() => viewLoading.value && !versions.value);
</script>

<template>
  <div v-if="!account" class="flex-1" />
  <div v-else-if="!selectedRepo" class="flex-1 flex items-center justify-center px-4 text-center">
    <span v-if="repos.length > 0" class="font-serif text-[20px] font-semibold text-muted leading-tight">{{ t('selectRepoFirst') }}</span>
  </div>
  <div v-else class="flex-1 min-h-0 overflow-hidden flex flex-col">
    <CloudRepoHeader :repo="selectedRepo" />

    <div v-if="firstLoad" class="flex-1 flex items-center justify-center text-xs text-muted">{{ t('loading') }}</div>
    <div v-else-if="viewError && !versions" class="flex-1 flex flex-col items-center justify-center px-6 text-center">
      <span class="font-serif text-[17px] font-semibold text-error leading-tight">{{ t('cloudLoadFailed') }}</span>
      <p class="mt-1.5 text-xs text-muted break-all">{{ viewError }}</p>
      <button class="btn btn-ghost btn-sm mt-2" @click="loadView(true)">{{ t('cloudRetry') }}</button>
    </div>
    <div v-else-if="!selectedRepo.default_branch" class="flex-1 flex items-center justify-center px-4 text-center">
      <span class="font-serif text-[18px] font-semibold text-muted leading-tight">{{ t('cloudEmptyRepo') }}</span>
    </div>
    <template v-else>
      <CloudBranchList />
      <div class="flex-1 min-h-0 flex flex-col overflow-hidden">
        <p v-if="viewError" class="shrink-0 px-5 py-1.5 text-[11px] text-error truncate" :title="viewError">{{ viewError }}</p>
        <CloudRecordList />
        <div
          v-if="records && records.commits.length === 0 && !viewLoading"
          class="flex-1 flex items-center justify-center px-4 text-center"
        >
          <span class="font-serif text-[17px] font-semibold text-muted">{{ t('cloudNoRecords') }}</span>
        </div>
      </div>
    </template>
  </div>
</template>
