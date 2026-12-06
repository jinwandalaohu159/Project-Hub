<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { useProjectStore } from "../composables/useProjectStore";
import { useI18n } from "../composables/useI18n";
import { usePersistentRef, clamp } from "../composables/usePersistentRef";
import { useVersionSwitch } from "../composables/useVersionSwitch";
import BranchManager from "./BranchManager.vue";
import PanelResizer from "./PanelResizer.vue";
import SwitchConfirmModal from "./SwitchConfirmModal.vue";
import { ArrowRightLeft, GitBranch, Loader2, Search } from "lucide-vue-next";
import { formatRelativeTime } from "../utils/time";

/** The list fits its versions up to this height (three and a half rows, so more of them show), then scrolls. */
const DEFAULT_BRANCH_LIST_MAX_HEIGHT = 180;
const MIN_BRANCH_LIST_HEIGHT = 44;
const MAX_BRANCH_LIST_HEIGHT = 420;

// The project's versions: search, management actions and the list to switch between them.

/** The search text; kept by the parent so it survives switching projects. */
const query = defineModel<string>("query", { required: true });

const { branches, branchesProjectId, switching } = useProjectStore();
const { t } = useI18n();
const { showModal, pendingBranch, unsavedChanges, switchingTarget, requestSwitch, chooseAction, cancel } =
  useVersionSwitch();

const branchListRef = ref<HTMLElement | null>(null);
const branchListMaxHeight = usePersistentRef("branch-list-max-height", DEFAULT_BRANCH_LIST_MAX_HEIGHT);

const currentBranch = computed(() => branches.value.find((branch) => branch.is_current) ?? null);

const filteredBranches = computed(() => {
  const needle = query.value.trim().toLowerCase();
  return branches.value
    .filter((branch) => {
      if (!needle) return true;
      return (
        branch.name.toLowerCase().includes(needle) ||
        (branch.last_commit_message ?? "").toLowerCase().includes(needle)
      );
    })
    .sort((a, b) => Number(b.is_current) - Number(a.is_current));
});

watch(
  () => currentBranch.value?.name,
  async () => {
    await nextTick();
    branchListRef.value?.scrollTo({ top: 0, behavior: "smooth" });
  }
);

function formatTime(iso: string | null): string {
  return formatRelativeTime(iso, t);
}

/** Dragging starts from the height on screen, which is less than the maximum while the list is short. */
function onBranchListResize(dy: number) {
  const contentHeight = branchListRef.value?.scrollHeight ?? branchListMaxHeight.value;
  const shown = Math.min(branchListMaxHeight.value, contentHeight);
  branchListMaxHeight.value = clamp(shown + dy, MIN_BRANCH_LIST_HEIGHT, MAX_BRANCH_LIST_HEIGHT);
}
</script>

<template>
  <div class="shrink-0 pl-5 pr-5 pt-2 pb-1.5 border-b border-border">
    <div class="flex items-center justify-between mb-1.5">
      <h3 class="text-xs font-semibold text-muted uppercase tracking-wider">{{ t('branches') }}</h3>
      <Transition name="fade">
        <span v-if="switching" class="inline-flex items-center gap-1 text-xs text-primary">
          <Loader2 :size="13" class="spin" />
          {{ t('switchingVersion') }}
        </span>
      </Transition>
    </div>
    <div class="relative mb-1.5">
      <Search :size="14" class="absolute left-3 top-1/2 -translate-y-1/2 text-muted pointer-events-none" />
      <input
        v-model="query"
        class="w-full h-8 pl-8 pr-3 text-xs bg-canvas border border-border rounded-md text-ink placeholder-text-muted focus:outline-none focus:border-primary focus:ring-1 focus:ring-primary/30 transition-colors"
        :placeholder="t('searchVersions')"
      />
    </div>
    <BranchManager />
  </div>

  <div
    ref="branchListRef"
    class="shrink-0 overflow-y-auto border-b border-border-subtle/70"
    :style="{ maxHeight: `${branchListMaxHeight}px` }"
  >
    <div v-if="branches.length === 0" class="flex flex-col items-center justify-center py-4">
      <span class="font-serif text-[17px] font-semibold text-muted">{{ t('noBranches') }}</span>
    </div>
    <div v-else-if="filteredBranches.length === 0" class="flex flex-col items-center justify-center py-4">
      <span class="font-serif text-[17px] font-semibold text-muted">{{ t('noVersionMatches') }}</span>
    </div>
    <!-- Re-keyed per project: another project's versions ease in instead of animating one by one. -->
    <TransitionGroup :key="branchesProjectId ?? ''" name="list" tag="div" class="relative swap-in">
      <div
        v-for="branch in filteredBranches"
        :key="branch.name"
        class="version-row group flex items-start gap-2.5 pl-[18px] pr-4 py-[7px] border-l-2 transition-colors"
        :class="[
          branch.is_current ? 'version-current border-l-success cursor-default' : 'border-l-transparent hover:bg-surface-raised cursor-pointer',
          switching && switchingTarget !== branch.name ? 'opacity-45 pointer-events-none' : ''
        ]"
        @click="!branch.is_current && requestSwitch(branch.name)"
      >
        <span v-if="branch.is_current" class="mt-[5px] w-2 h-2 rounded-full bg-success shrink-0 mx-[3px]"></span>
        <GitBranch v-else :size="14" class="mt-[3px] shrink-0 text-muted group-hover:text-ink transition-colors" />
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2 min-w-0">
            <span
              class="text-[13px] truncate"
              :class="branch.is_current ? 'text-success font-semibold' : 'text-ink font-medium'"
            >{{ branch.name }}</span>
            <span
              v-if="branch.is_current"
              class="shrink-0 rounded bg-success/15 px-1.5 text-[11px] leading-[18px] text-success"
            >{{ t('current') }}</span>
            <span v-if="branch.last_commit_time" class="ml-auto shrink-0 text-[11px] text-muted">
              {{ formatTime(branch.last_commit_time) }}
            </span>
          </div>
          <div class="mt-0.5 flex items-center gap-2 min-w-0 text-xs text-muted">
            <span class="truncate flex-1">{{ branch.last_commit_message || t('unknown') }}</span>
            <span
              v-if="switchingTarget === branch.name"
              class="shrink-0 inline-flex items-center gap-1 text-primary"
            >
              <Loader2 :size="12" class="spin" />
              {{ t('switchingVersion') }}
            </span>
            <span
              v-else-if="!branch.is_current"
              class="shrink-0 inline-flex items-center gap-1 text-primary opacity-0 group-hover:opacity-100 transition-opacity"
            >
              <ArrowRightLeft :size="12" />
              {{ t('switchToVersion') }}
            </span>
          </div>
        </div>
      </div>
    </TransitionGroup>
  </div>
  <PanelResizer direction="vertical" @resize="onBranchListResize" @reset="branchListMaxHeight = DEFAULT_BRANCH_LIST_MAX_HEIGHT" />

  <SwitchConfirmModal
    :open="showModal"
    :changes="unsavedChanges"
    :target="pendingBranch ?? ''"
    @choose="chooseAction"
    @cancel="cancel"
  />
</template>

<style scoped>
.version-row + .version-row {
  border-top: 1px solid color-mix(in srgb, var(--color-border-subtle) 70%, transparent);
}

.version-current {
  background: color-mix(in srgb, var(--color-success) 8%, transparent);
}
</style>
