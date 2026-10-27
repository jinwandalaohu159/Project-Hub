<script setup lang="ts">
import { onMounted } from "vue";
import { open as chooseFolder } from "@tauri-apps/plugin-dialog";
import { FolderOpen, RotateCcw } from "lucide-vue-next";
import HelpTip from "./HelpTip.vue";
import { useCloudImportDir } from "../../composables/useCloudImportDir";
import { useI18n } from "../../composables/useI18n";
import { useToast } from "../../composables/useToast";
import { errorText } from "../../utils/errors";
import { isTauri } from "../../utils/env";

/** Where repositories imported from the cloud are put on this computer. */
const { t } = useI18n();
const toast = useToast();
const { importDir, loadImportDir, setImportDir } = useCloudImportDir();

onMounted(() => {
  if (isTauri()) void loadImportDir().catch(() => undefined);
});

async function change(path: string | null) {
  try {
    await setImportDir(path);
  } catch (error) {
    toast.error(errorText(error, t));
  }
}

async function choose() {
  const selected = await chooseFolder({ directory: true, multiple: false, defaultPath: importDir.value?.path });
  if (typeof selected === "string") await change(selected);
}
</script>

<template>
  <div class="setting-group">
    <label class="setting-label">{{ t('cloudImportDirSetting') }}<HelpTip :text="t('cloudImportDirHelp')" :size="12" /></label>
    <div class="setting-card flex items-center gap-3">
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm text-ink" :title="importDir?.path">{{ importDir?.path ?? '' }}</div>
        <div v-if="importDir?.is_default" class="mt-0.5 text-[11px] text-muted">{{ t('cloudImportDirDefault') }}</div>
      </div>
      <button v-if="importDir && !importDir.is_default" class="btn btn-ghost btn-sm shrink-0" @click="change(null)">
        <RotateCcw :size="13" />{{ t('cloudImportDirReset') }}
      </button>
      <button class="btn btn-secondary btn-sm shrink-0" @click="choose">
        <FolderOpen :size="13" />{{ t('cloudImportChange') }}
      </button>
    </div>
  </div>
</template>
