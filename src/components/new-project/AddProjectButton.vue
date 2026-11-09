<script setup lang="ts">
import { ref } from "vue";
import { FolderOpen, FolderPlus, Plus } from "lucide-vue-next";
import Tooltip from "../Tooltip.vue";
import ContextMenu from "../ContextMenu.vue";
import NewProjectDialog from "./NewProjectDialog.vue";
import { useProjectStore } from "../../composables/useProjectStore";
import { useI18n } from "../../composables/useI18n";

/** The project panel's "+": start a new project (here or on GitHub), or add a folder that exists. */
defineProps<{ buttonClass: string }>();

const { t } = useI18n();
const { addProject } = useProjectStore();

const button = ref<HTMLElement | null>(null);
const menu = ref<{ x: number; y: number } | null>(null);
const creating = ref(false);

function toggleMenu() {
  if (menu.value) {
    menu.value = null;
    return;
  }
  const box = button.value?.getBoundingClientRect();
  if (box) menu.value = { x: box.left, y: box.bottom + 4 };
}

function startNew() {
  menu.value = null;
  creating.value = true;
}

function addExisting() {
  menu.value = null;
  void addProject();
}
</script>

<template>
  <Tooltip :text="t('addProject')">
    <button ref="button" :class="buttonClass" :aria-expanded="menu !== null" @click.stop="toggleMenu">
      <Plus :size="17" />
    </button>
  </Tooltip>
  <ContextMenu :at="menu" :anchor="button" :min-width="200" @close="menu = null">
    <button class="menu-item" @click="startNew">
      <FolderPlus :size="14" class="text-muted" />{{ t('newProject') }}
    </button>
    <button class="menu-item" @click="addExisting">
      <FolderOpen :size="14" class="text-muted" />{{ t('addExistingFolder') }}
    </button>
  </ContextMenu>
  <NewProjectDialog :open="creating" @close="creating = false" />
</template>
