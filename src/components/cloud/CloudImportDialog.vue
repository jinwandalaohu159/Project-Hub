<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { open as chooseFolder } from "@tauri-apps/plugin-dialog";
import { FolderOpen, Loader2 } from "lucide-vue-next";
import ModalShell from "../ModalShell.vue";
import { useCloudImport } from "../../composables/useCloudImport";
import { useCloudImportDir } from "../../composables/useCloudImportDir";
import { useI18n } from "../../composables/useI18n";
import { useToast } from "../../composables/useToast";
import { errorText } from "../../utils/errors";
import { joinNativePath } from "../../utils/path";
import type { CloudRepo } from "../../types";

/** Asks where to put a cloud repository on this computer, then brings it over as a local project. */
const props = defineProps<{ open: boolean; repo: CloudRepo }>();
const emit = defineEmits<{ close: [] }>();

const { t } = useI18n();
const toast = useToast();
const { importRepo, openLocal } = useCloudImport();
const { loadImportDir } = useCloudImportDir();

const parent = ref("");
const folder = ref("");
const busy = ref(false);
const error = ref<string | null>(null);

/** The folder the repository will be in. */
const target = computed(() => (folder.value.trim() ? joinNativePath(parent.value, folder.value.trim()) : parent.value));

// Each time it opens: the folder from the settings and the repository's own name.
watch(
  () => props.open,
  async (open) => {
    if (!open) return;
    error.value = null;
    folder.value = props.repo.name;
    parent.value = (await loadImportDir().catch(() => null))?.path ?? "";
  },
  { immediate: true },
);

/** Another folder for this import only; the settings keep the usual one. */
async function changeParent() {
  const selected = await chooseFolder({ directory: true, multiple: false, defaultPath: parent.value || undefined });
  if (typeof selected === "string") parent.value = selected;
}

async function submit() {
  if (busy.value || !parent.value || !folder.value.trim()) return;
  busy.value = true;
  error.value = null;
  try {
    const project = await importRepo(props.repo, parent.value, folder.value);
    toast.success(t("cloudImported", { name: project.name }), { detail: project.path });
    emit("close");
    await openLocal(project.id);
  } catch (failure) {
    error.value = errorText(failure, t);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalShell
    :open="open"
    :title="t('cloudImportTitle')"
    :subtitle="t('cloudImportSubtitle', { name: repo.full_name })"
    width="500px"
    :busy="busy"
    @close="emit('close')"
  >
    <form id="cloud-import-form" class="space-y-3" @submit.prevent="submit">
      <div>
        <span class="field-label">{{ t('cloudImportLocation') }}</span>
        <div class="flex gap-2">
          <input :value="parent" class="field flex-1 min-w-0" readonly spellcheck="false" />
          <button type="button" class="btn btn-secondary shrink-0" :disabled="busy" @click="changeParent">
            <FolderOpen :size="14" />{{ t('cloudImportChange') }}
          </button>
        </div>
      </div>
      <label class="block">
        <span class="field-label">{{ t('cloudImportFolder') }}</span>
        <input v-model="folder" class="field" spellcheck="false" :disabled="busy" />
      </label>
      <p class="text-xs text-muted break-all">{{ t('cloudImportTarget') }} <span class="text-ink">{{ target }}</span></p>
      <p v-if="error" class="text-xs text-error break-all">{{ error }}</p>
    </form>
    <template #footer>
      <button type="button" class="btn btn-ghost" :disabled="busy" @click="emit('close')">{{ t('cancel') }}</button>
      <button type="submit" form="cloud-import-form" class="btn btn-primary" :disabled="busy || !parent || !folder.trim()">
        <Loader2 v-if="busy" :size="14" class="spin" />
        {{ busy ? t('cloudImporting') : t('cloudImportConfirm') }}
      </button>
    </template>
  </ModalShell>
</template>
