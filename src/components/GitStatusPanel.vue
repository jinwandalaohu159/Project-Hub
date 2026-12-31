<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { useProjectStore } from "../composables/useProjectStore";
import { useI18n } from "../composables/useI18n";
import { watch, ref, computed } from "vue";
import { useProjectEvents } from "../composables/useProjectEvents";
import { useAppLog } from "../composables/useAppLog";
import { useToast } from "../composables/useToast";
import { usePersistentRef, clamp } from "../composables/usePersistentRef";
import { errorText } from "../utils/errors";
import { changeDisplayPath } from "../utils/path";
import type { SaveOutcome, StatusSummary } from "../types";
import { Save } from "lucide-vue-next";
import SaveVersionDialog from "./SaveVersionDialog.vue";
import { useProjectData } from "../composables/useProjectData";
import { createCoalescedRuns } from "../utils/coalescedRuns";
import { changeSelectionFor } from "../composables/useChangeSelection";
import PanelResizer from "./PanelResizer.vue";
import FileStatusChip from "./FileStatusChip.vue";

const STATUS_DISPLAY_LIMIT = 200;
const DEFAULT_LIST_HEIGHT = 120;

const { selectedProject, branches, loadBranches } = useProjectStore();
const { t } = useI18n();
const {
  workingTreeRefreshToken,
  notifyVersionSaved,
  setWorkingTreeChangeCount,
} = useProjectEvents();
const { logOperation } = useAppLog();
const toast = useToast();
// The unsaved changes on screen: the project's last known list at once, then the fresh one.
const noChanges = (): StatusSummary => ({ files: [], total: 0, truncated: false });
const status = useProjectData("status", noChanges);
const changes = computed(() => status.data.value.files);
const totalChanges = computed(() => status.data.value.total);
const truncatedChanges = computed(() => status.data.value.truncated);
const showSaveDialog = ref(false);
const saving = ref(false);
const listHeight = usePersistentRef("changes-list-height", DEFAULT_LIST_HEIGHT);
const statusLoads = createCoalescedRuns();
/** The project being saved; the save itself reads its changes again at the end. */
let savingProjectId: string | null = null;

const currentBranch = computed(() => branches.value.find((branch) => branch.is_current)?.name ?? "");

// Which changes the next save records: all of them unless some are unticked.
const selection = computed(() => (status.projectId.value ? changeSelectionFor(status.projectId.value) : null));
const listedPaths = computed(() => changes.value.map((file) => file.path));
const pickedCount = computed(() => selection.value?.count(listedPaths.value, totalChanges.value) ?? totalChanges.value);
const pickedChanges = computed(() => changes.value.filter((file) => selection.value?.isPicked(file.path) ?? true));
const allPicked = computed(() => pickedCount.value === totalChanges.value);

function toggleAll() {
  selection.value?.pickAll(!allPicked.value);
}

watch(totalChanges, setWorkingTreeChangeCount, { immediate: true });

async function loadStatus() {
  const project = selectedProject.value;
  if (!project || project.missing) {
    status.clear();
    return;
  }
  status.restore(project.id);
  if (savingProjectId === project.id) return;
  await statusLoads(project.id, async () => {
    const onScreen = () => selectedProject.value?.id === project.id;
    try {
      const summary = await invoke<StatusSummary>("get_git_status_summary", {
        repoPath: project.path,
        limit: STATUS_DISPLAY_LIMIT,
      });
      // Read before the save now running: outdated.
      if (savingProjectId === project.id) return;
      if (!onScreen()) {
        status.remember(project.id, summary);
        return;
      }
      status.update(project.id, summary);
      // Saved or undone meanwhile: a change no longer listed is no longer ticked or unticked. Only
      // after a successful read: a failed one must not wipe out what the user unticked.
      changeSelectionFor(project.id).keepListed(summary.files.map((file) => file.path));
    } catch {
      if (onScreen()) status.show(project.id, noChanges());
    }
  });
}

watch([selectedProject, workingTreeRefreshToken], () => void loadStatus(), { immediate: true });

async function saveVersion(input: { title: string; description: string }) {
  const project = selectedProject.value;
  if (!project || saving.value) return;

  const title = input.title || t("defaultSaveMessage");
  const message = input.description ? `${title}\n\n${input.description}` : title;
  const selected = changeSelectionFor(project.id);
  saving.value = true;
  savingProjectId = project.id;

  try {
    const outcome = await invoke<SaveOutcome>("git_save_version", {
      repoPath: project.path,
      message,
      ...selected.request(),
    });
    showSaveDialog.value = false;
    // What is left (unticked changes) starts out ticked again for the next save.
    selected.pickAll(true);
    if (!outcome.recorded) {
      toast.warning(t("nothingSaved"));
      return;
    }
    await loadBranches();
    await logOperation(project, "save.create", `${project.name}: ${title}`);
    notifyVersionSaved();
    toast.success(t("savedVersionToast", { title }));
  } catch (error) {
    toast.error(errorText(error, t, "saveFailed"));
  } finally {
    saving.value = false;
    savingProjectId = null;
    await loadStatus();
  }
}

function onListResize(dy: number) {
  listHeight.value = clamp(listHeight.value + dy, 48, 520);
}

</script>

<template>
  <Transition name="rise">
    <div v-if="totalChanges > 0" class="shrink-0 border-t border-border bg-surface">
      <div class="pl-5 pr-4 pt-2.5">
        <div class="flex items-center justify-between mb-1.5">
          <label class="flex items-center gap-2 cursor-pointer select-none">
            <input
              type="checkbox"
              class="change-check"
              :checked="allPicked"
              :indeterminate="pickedCount > 0 && !allPicked"
              @change="toggleAll"
            />
            <h3 class="text-xs font-semibold text-muted uppercase tracking-wider">{{ t('changes') }}</h3>
          </label>
          <span class="text-[11px] text-muted">
            {{ t('changesSummary', { shown: pickedCount, total: totalChanges }) }}
          </span>
        </div>
        <div class="overflow-y-auto" :style="{ height: `${listHeight}px` }">
          <label
            v-for="file in changes"
            :key="file.path"
            class="flex items-center gap-2 py-1 text-xs cursor-pointer select-none transition-opacity"
            :class="selection?.isPicked(file.path) === false ? 'opacity-50' : ''"
          >
            <input
              type="checkbox"
              class="change-check"
              :checked="selection?.isPicked(file.path) ?? true"
              @change="selection?.toggle(file.path)"
            />
            <FileStatusChip :status="file.status" />
            <span class="truncate text-muted flex-1" :title="changeDisplayPath(file)">
              <template v-if="file.old_path">{{ file.old_path }} → </template>{{ file.path }}
            </span>
          </label>
          <div v-if="truncatedChanges" class="pt-1 pb-2 text-[11px] text-muted">
            {{ t('changesTruncated', { limit: changes.length, total: totalChanges }) }}
          </div>
        </div>
      </div>
      <PanelResizer direction="vertical" @resize="onListResize" @reset="listHeight = DEFAULT_LIST_HEIGHT" />
      <div class="pl-5 pr-4 py-2.5">
        <button
          class="btn btn-primary w-full"
          :disabled="saving || pickedCount === 0"
          @click="showSaveDialog = true"
        >
          <Save :size="14" />
          {{ allPicked ? t('saveVersion') : t('savePicked', { count: pickedCount }) }}
        </button>
      </div>
      <SaveVersionDialog
        :open="showSaveDialog"
        :saving="saving"
        :changes="pickedChanges"
        :total="pickedCount"
        :branch="currentBranch"
        @save="saveVersion"
        @close="showSaveDialog = false"
      />
    </div>
  </Transition>
</template>

<style scoped>
.change-check {
  flex: none;
  width: 13px;
  height: 13px;
  margin: 0;
  accent-color: var(--color-primary);
  cursor: pointer;
}
</style>
