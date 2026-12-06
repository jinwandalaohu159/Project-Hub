<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Cloud, ExternalLink } from "lucide-vue-next";
import Tooltip from "../Tooltip.vue";
import FileTreeNode from "../FileTreeNode.vue";
import { useCloudRepos } from "../../composables/useCloudRepos";
import { useCloudView } from "../../composables/useCloudView";
import { useCloudFiles } from "../../composables/useCloudFiles";
import { useI18n } from "../../composables/useI18n";
import { useCodePanel } from "../../composables/useCodePanel";
import { fileUrl, repoUrl } from "../../utils/githubUrls";
import type { FileNode } from "../../composables/useFileStore";

/** The files of the cloud version on screen; read only, opened in the content panel. */
const { t } = useI18n();
const { selectedRepo } = useCloudRepos();
const { viewedBranch, viewLoading } = useCloudView();
const { nodes, truncated, treeKey, treeLoading, treeError, selectedFile, loadTree, selectFile } = useCloudFiles();

const codePanel = useCodePanel();
const expandedDirs = ref(new Set<string>());
const activePath = ref<string | null>(null);

onMounted(() => void loadTree());

// Another repository opens with its folders closed.
watch(
  () => selectedRepo.value?.full_name,
  () => {
    expandedDirs.value = new Set();
    activePath.value = null;
  },
);

function toggleDir(path: string) {
  const next = new Set(expandedDirs.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  expandedDirs.value = next;
}

function activate(node: FileNode) {
  activePath.value = node.path;
}

/** Double-click: the file opens in the content panel, which comes back if it was folded away. */
function openFile(path: string) {
  selectFile(path);
  codePanel.reveal();
}

function openOnGithub() {
  const repo = selectedRepo.value;
  const branch = viewedBranch.value;
  if (!repo || !branch) return;
  const file = selectedFile.value;
  void openUrl(file ? fileUrl(repo, branch, file.path) : repoUrl(repo, branch));
}
</script>

<template>
  <aside class="h-full bg-surface flex flex-col">
    <div class="flex items-center justify-between gap-2 px-2 py-1.5 border-b border-border-subtle">
      <div class="min-w-0 flex items-center gap-1.5 text-xs text-muted">
        <Cloud :size="12" class="shrink-0" />
        <span class="truncate">{{ selectedRepo ? `${selectedRepo.name} · ${viewedBranch ?? ''}` : t('files') }}</span>
      </div>
      <Tooltip :text="t('openOnGithub')" position="bottom">
        <button
          class="w-7 h-7 flex items-center justify-center rounded-md text-muted hover:text-ink hover:bg-surface-raised disabled:opacity-40 disabled:cursor-not-allowed transition-colors"
          :disabled="!selectedRepo || !viewedBranch"
          @click="openOnGithub"
        >
          <ExternalLink :size="14" />
        </button>
      </Tooltip>
    </div>
    <div class="flex-1 overflow-y-auto p-2">
      <div v-if="!selectedRepo" class="flex flex-col items-center justify-center py-8 px-3 text-center">
        <span class="font-serif text-[20px] font-semibold text-muted leading-tight">{{ t('selectRepoToViewFiles') }}</span>
      </div>
      <div v-else-if="treeError && !treeKey" class="flex flex-col items-center justify-center py-8 px-3 text-center">
        <span class="font-serif text-[18px] font-semibold text-error leading-tight">{{ t('unableToLoadFiles') }}</span>
        <span class="mt-2 text-xs text-muted break-all">{{ treeError }}</span>
        <button class="btn btn-ghost btn-sm mt-2" @click="loadTree">{{ t('cloudRetry') }}</button>
      </div>
      <div v-else-if="(treeLoading || viewLoading) && nodes.length === 0" class="flex flex-col items-center justify-center py-8">
        <span class="text-xs text-muted">{{ t('loadingFiles') }}</span>
      </div>
      <div v-else-if="!selectedRepo.default_branch || (treeKey && nodes.length === 0)" class="flex flex-col items-center justify-center py-8">
        <span class="font-serif text-[22px] font-semibold text-muted leading-tight">{{ t('emptyProject') }}</span>
      </div>
      <div v-else :key="selectedRepo.full_name" class="swap-in transition-opacity" :class="{ 'opacity-50': treeLoading }">
        <FileTreeNode
          v-for="node in nodes"
          :key="node.path"
          :node="node"
          :depth="0"
          :selected-path="selectedFile?.path ?? null"
          :active-path="activePath"
          :dragging-path="null"
          :drag-target-path="null"
          :suppress-click="false"
          :expanded-dirs="expandedDirs"
          @toggle-dir="toggleDir"
          @select-file="selectFile"
          @open-file="openFile"
          @activate-node="activate"
        />
        <p v-if="truncated" class="mt-2 px-2 text-[11px] text-warning">{{ t('cloudTreeTruncated') }}</p>
      </div>
    </div>
  </aside>
</template>
