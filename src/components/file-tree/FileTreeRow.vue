<script lang="ts">
/** Every row is exactly this high, in pixels (see VirtualRows). */
export const FILE_ROW_HEIGHT = 24;

const BADGES: Record<string, string> = {
  ts: "TS", tsx: "TX", js: "JS", vue: "VU",
  rs: "RS", py: "PY", json: "{}", md: "MD", css: "CS",
  html: "HT", toml: "TM", yaml: "YL",
};
</script>

<script setup lang="ts">
import { computed } from "vue";
import type { FileNode } from "../../composables/useFileStore";
import { Folder, FolderOpen, File, Loader2 } from "lucide-vue-next";

const props = defineProps<{
  node: FileNode;
  depth: number;
  expanded: boolean;
  selected: boolean;
  active: boolean;
  dropTarget: boolean;
}>();

const icon = computed(() => {
  if (props.node.is_loading) return Loader2;
  if (!props.node.is_dir) return File;
  return props.expanded ? FolderOpen : Folder;
});

const badge = computed(() => {
  if (props.node.is_dir) return null;
  return BADGES[props.node.name.split(".").pop()?.toLowerCase() ?? ""] ?? null;
});
</script>

<template>
  <div
    data-file-tree-node="true"
    :data-file-path="node.path"
    :data-file-is-dir="node.is_dir ? 'true' : 'false'"
    class="flex items-center gap-1 px-2 cursor-pointer rounded-sm transition-colors text-[12px] select-none"
    :class="[
      selected ? 'bg-surface-overlay text-ink' : active ? 'bg-surface-raised text-ink' : 'hover:bg-surface-raised text-ink',
      dropTarget ? 'outline outline-1 outline-primary/70 bg-primary/10' : ''
    ]"
    :style="{ height: `${FILE_ROW_HEIGHT}px`, paddingLeft: `${depth * 12 + 4}px` }"
  >
    <component :is="icon" :size="14" class="shrink-0 text-muted" :class="node.is_loading ? 'animate-spin' : ''" />
    <span class="truncate">{{ node.name }}</span>
    <span v-if="badge" class="ml-auto text-[11px] font-mono px-1 rounded-sm bg-surface-raised text-muted leading-4">{{ badge }}</span>
  </div>
</template>
