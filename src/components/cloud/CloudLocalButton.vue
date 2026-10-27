<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { Download, FolderOpen } from "lucide-vue-next";
import CloudImportDialog from "./CloudImportDialog.vue";
import { useCloudImport } from "../../composables/useCloudImport";
import { useProjectStore } from "../../composables/useProjectStore";
import { useI18n } from "../../composables/useI18n";
import type { CloudRepo } from "../../types";

/** Goes to the repository's local project, or brings the repository to this computer when it has none. */
const props = defineProps<{ repo: CloudRepo }>();

const { t } = useI18n();
const { loadLocalLinks, localProjectOf, openLocal } = useCloudImport();
const { projects } = useProjectStore();

const importing = ref(false);
const localProject = computed(() => localProjectOf(props.repo));

// Which repositories have a local project changes with the local list.
onMounted(() => void loadLocalLinks());
watch(() => projects.value.length, () => void loadLocalLinks());
</script>

<template>
  <button v-if="localProject" class="btn btn-secondary btn-sm" @click="openLocal(localProject)">
    <FolderOpen :size="13" />{{ t('cloudOpenLocal') }}
  </button>
  <button v-else class="btn btn-secondary btn-sm" @click="importing = true">
    <Download :size="13" />{{ t('cloudImport') }}
  </button>
  <CloudImportDialog :open="importing" :repo="repo" @close="importing = false" />
</template>
