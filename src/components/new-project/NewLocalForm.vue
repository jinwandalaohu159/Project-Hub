<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { open as chooseFolder } from "@tauri-apps/plugin-dialog";
import { FolderOpen } from "lucide-vue-next";
import { useNewProject } from "../../composables/useNewProject";
import { folderNameProblem } from "../../utils/names";
import { useCloudImportDir } from "../../composables/useCloudImportDir";
import { usePersistentRef } from "../../composables/usePersistentRef";
import { useI18n } from "../../composables/useI18n";
import { errorText } from "../../utils/errors";
import { joinNativePath } from "../../utils/path";

/**
 * A new, empty project folder: where it goes, its name, and the full path that makes, spelled out
 * so there is no doubt which folder will be created.
 */
const emit = defineEmits<{ state: [{ ready: boolean; busy: boolean }]; done: [] }>();

const { t } = useI18n();
const { createLocal } = useNewProject();
const { loadImportDir } = useCloudImportDir();

/** The last place a project was started in; at first, the import folder from the settings. */
const lastParent = usePersistentRef<string | null>("new-project-location", null);
const parent = ref(lastParent.value ?? "");
const name = ref("");
const description = ref("");
const readme = ref(true);
const busy = ref(false);
const failure = ref<string | null>(null);
const taken = ref(false);

onMounted(async () => {
  if (!parent.value) parent.value = (await loadImportDir().catch(() => null))?.path ?? "";
});

const trimmed = computed(() => name.value.trim());
const target = computed(() => (parent.value && trimmed.value ? joinNativePath(parent.value, trimmed.value) : ""));
const problem = computed(() => {
  const code = folderNameProblem(name.value);
  if (code) return errorText(code, t);
  return taken.value ? t("newProjectExists") : null;
});
const ready = computed(() => !!target.value && !problem.value);

// The name is checked against the disk as it is typed, so a clash shows before creating.
let checkToken = 0;
watch(target, async (path) => {
  const token = ++checkToken;
  taken.value = false;
  failure.value = null;
  if (!path || folderNameProblem(name.value)) return;
  const { exists } = await import("@tauri-apps/plugin-fs");
  const found = await exists(path).catch(() => false);
  if (token === checkToken) taken.value = found;
});

watch([ready, busy], () => emit("state", { ready: ready.value, busy: busy.value }), { immediate: true });

async function changeParent() {
  const selected = await chooseFolder({ directory: true, multiple: false, defaultPath: parent.value || undefined });
  if (typeof selected === "string") parent.value = selected;
}

async function submit() {
  if (!ready.value || busy.value) return;
  busy.value = true;
  failure.value = null;
  try {
    await createLocal(parent.value, trimmed.value, description.value, readme.value);
    lastParent.value = parent.value;
    emit("done");
  } catch (error) {
    failure.value = errorText(error, t);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <form id="new-local-form" class="space-y-3" @submit.prevent="submit">
    <div>
      <span class="field-label">{{ t('newProjectLocation') }}</span>
      <div class="flex gap-2">
        <input :value="parent" class="field flex-1 min-w-0" readonly spellcheck="false" :title="parent" />
        <button type="button" class="btn btn-secondary shrink-0" :disabled="busy" @click="changeParent">
          <FolderOpen :size="14" />{{ t('cloudImportChange') }}
        </button>
      </div>
    </div>
    <label class="block">
      <span class="field-label">{{ t('newProjectName') }}</span>
      <input
        v-model="name"
        data-autofocus
        class="field"
        :class="{ invalid: problem }"
        spellcheck="false"
        :placeholder="t('newProjectNamePlaceholder')"
        :disabled="busy"
      />
    </label>
    <label class="block">
      <span class="field-label">{{ t('newRepoDescription') }}</span>
      <input
        v-model="description"
        class="field"
        :placeholder="readme ? t('newProjectDescriptionPlaceholder') : t('newProjectDescriptionNeedsReadme')"
        :disabled="busy || !readme"
      />
    </label>
    <label class="flex items-center gap-2 text-xs text-muted cursor-pointer">
      <input v-model="readme" type="checkbox" class="accent-primary" :disabled="busy" />
      {{ t('newProjectReadme') }}
    </label>
    <div>
      <span class="field-label">{{ t('newProjectPath') }}</span>
      <div class="path-preview" :class="{ empty: !target }">{{ target || joinNativePath(parent || '…', t('newProjectNamePlaceholder')) }}</div>
    </div>
    <p v-if="problem || failure" class="text-xs text-error break-all">{{ problem || failure }}</p>
  </form>
</template>
