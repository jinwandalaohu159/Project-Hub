<script setup lang="ts">
import { computed } from "vue";
import type { FileNode } from "../../composables/useFileStore";
import { visibleRows, type TreeRow } from "../../utils/fileTree";
import VirtualRows from "../VirtualRows.vue";
import FileTreeRow, { FILE_ROW_HEIGHT } from "./FileTreeRow.vue";

/** A file tree with its open folders, local or in the cloud. */
const props = withDefaults(
  defineProps<{
    nodes: FileNode[];
    expandedDirs: Set<string>;
    /** The element that scrolls the tree. */
    scroller: HTMLElement | null;
    selectedPath: string | null;
    activePath: string | null;
    /** The folder a dragged file would land in. */
    dropPath?: string | null;
    /** The next click ends a drag and opens nothing. */
    suppressClick?: boolean;
  }>(),
  { dropPath: null, suppressClick: false },
);

const emit = defineEmits<{
  toggleDir: [path: string];
  selectFile: [path: string];
  /** Double-clicked: open the file where it can be read. */
  openFile: [path: string];
  nodeContextMenu: [event: MouseEvent, node: FileNode];
  activateNode: [node: FileNode];
  nodeMouseDown: [event: MouseEvent, node: FileNode];
  clickSuppressed: [];
}>();

const rows = computed(() => visibleRows(props.nodes, props.expandedDirs));
const pathOf = (row: TreeRow<FileNode>) => row.node.path;

function press(node: FileNode) {
  if (props.suppressClick) {
    emit("clickSuppressed");
    return;
  }
  emit("activateNode", node);
  if (node.is_dir) emit("toggleDir", node.path);
  else emit("selectFile", node.path);
}

function open(node: FileNode) {
  if (!node.is_dir && !props.suppressClick) emit("openFile", node.path);
}
</script>

<template>
  <VirtualRows v-slot="{ item: { node, depth } }" :items="rows" :row-height="FILE_ROW_HEIGHT" :key-of="pathOf" :scroller="scroller">
    <FileTreeRow
      :node="node"
      :depth="depth"
      :expanded="expandedDirs.has(node.path)"
      :selected="node.path === selectedPath"
      :active="node.path === activePath"
      :drop-target="node.is_dir && node.path === dropPath"
      @click="press(node)"
      @dblclick="open(node)"
      @contextmenu.prevent.stop="emit('nodeContextMenu', $event, node)"
      @mousedown.left="emit('nodeMouseDown', $event, node)"
    />
  </VirtualRows>
</template>
