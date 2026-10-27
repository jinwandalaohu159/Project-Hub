<script setup lang="ts">
import { ref, watch } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ChevronRight, ExternalLink, Loader2 } from "lucide-vue-next";
import { useCloudRepos } from "../../composables/useCloudRepos";
import { useCloudView } from "../../composables/useCloudView";
import { useI18n } from "../../composables/useI18n";
import { formatRelativeTime } from "../../utils/time";
import { commitUrl } from "../../utils/githubUrls";

/** The records of the cloud version on screen, newest first, a page at a time. */
const { t } = useI18n();
const { selectedRepo } = useCloudRepos();
const { records, viewedBranch, loadingMore, loadMore } = useCloudView();

const expanded = ref(new Set<string>());
const scroller = ref<HTMLElement | null>(null);

// Another repository or version starts from the top.
watch([() => selectedRepo.value?.full_name, viewedBranch], () => {
  if (scroller.value) scroller.value.scrollTop = 0;
});

function toggle(hash: string) {
  const next = new Set(expanded.value);
  if (next.has(hash)) next.delete(hash);
  else next.add(hash);
  expanded.value = next;
}

function openRecord(hash: string) {
  if (selectedRepo.value) void openUrl(commitUrl(selectedRepo.value, hash));
}

/** Loads the next page as the end of the list comes into view. */
function onScroll() {
  const el = scroller.value;
  if (el && records.value?.next && el.scrollTop + el.clientHeight > el.scrollHeight - 120) void loadMore();
}
</script>

<template>
  <div v-if="records && records.commits.length > 0" class="flex-1 min-h-0 flex flex-col border-t border-border">
    <div class="shrink-0 pl-5 pr-4 py-1.5 border-b border-border flex items-center justify-between">
      <h3 class="text-xs font-semibold text-muted uppercase tracking-wider">{{ t('history') }}</h3>
      <span class="text-[11px] text-muted">{{ records.total }}</span>
    </div>
    <div ref="scroller" class="relative flex-1 min-h-0 overflow-y-auto" @scroll.passive="onScroll">
      <div :key="`${selectedRepo?.full_name}@${viewedBranch}`" class="swap-in">
        <div
          v-for="commit in records.commits"
          :key="commit.hash"
          class="group pl-5 pr-4 py-2 border-b border-border/50 hover:bg-surface-raised transition-colors"
        >
          <div class="flex items-start gap-2">
            <button
              class="mt-0.5 -ml-1 h-4 w-4 shrink-0 flex items-center justify-center rounded text-muted hover:text-ink"
              :class="commit.body ? '' : 'invisible'"
              :title="t('showDetails')"
              @click="toggle(commit.hash)"
            >
              <ChevronRight :size="13" class="transition-transform duration-200" :class="{ 'rotate-90': expanded.has(commit.hash) }" />
            </button>
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2">
                <span class="text-xs text-ink truncate flex-1">{{ commit.message }}</span>
                <span class="text-xs text-muted shrink-0">{{ commit.time ? formatRelativeTime(commit.time, t) : t('unknown') }}</span>
              </div>
              <Transition name="rise">
                <p
                  v-if="commit.body && expanded.has(commit.hash)"
                  class="mt-1 whitespace-pre-line break-words text-[11.5px] leading-5 text-muted"
                >{{ commit.body }}</p>
              </Transition>
              <div class="mt-1 flex items-center gap-2 text-[11px] text-muted">
                <span class="truncate">{{ commit.author }}</span>
                <span class="shrink-0 font-mono">{{ commit.hash.slice(0, 7) }}</span>
                <span class="truncate">{{ commit.time ? new Date(commit.time).toLocaleString() : '' }}</span>
              </div>
            </div>
            <button
              class="mt-0.5 shrink-0 text-muted opacity-0 group-hover:opacity-100 hover:text-ink transition-opacity"
              :title="t('cloudOpenRecord')"
              @click="openRecord(commit.hash)"
            >
              <ExternalLink :size="13" />
            </button>
          </div>
        </div>
        <div v-if="records.next" class="flex justify-center py-2">
          <button class="btn btn-ghost btn-sm" :disabled="loadingMore" @click="loadMore">
            <Loader2 v-if="loadingMore" :size="13" class="spin" />
            {{ t('cloudLoadMore') }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
