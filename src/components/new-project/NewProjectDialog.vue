<script setup lang="ts">
import { ref, watch } from "vue";
import { Cloud, HardDrive, Loader2 } from "lucide-vue-next";
import ModalShell from "../ModalShell.vue";
import NewLocalForm from "./NewLocalForm.vue";
import NewCloudForm from "./NewCloudForm.vue";
import { useCloudMode, type ProjectMode } from "../../composables/useCloudMode";
import { useI18n } from "../../composables/useI18n";

/** Starts a project from nothing, on this computer or on GitHub. Opens on the side the panel shows. */
const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: [] }>();

const { t } = useI18n();
const { mode } = useCloudMode();

const kind = ref<ProjectMode>(mode.value);
const state = ref({ ready: false, busy: false });

watch(
  () => props.open,
  (open) => {
    if (open) kind.value = mode.value;
  },
);

const kinds = [
  { value: "local", icon: HardDrive, label: "projectModeLocal" },
  { value: "cloud", icon: Cloud, label: "projectModeCloud" },
] as const;
</script>

<template>
  <ModalShell :open="open" :title="t('newProjectTitle')" width="480px" :busy="state.busy" @close="emit('close')">
    <div class="kind-switch" role="tablist">
      <button
        v-for="option in kinds"
        :key="option.value"
        type="button"
        role="tab"
        class="kind-option"
        :class="{ active: kind === option.value }"
        :aria-selected="kind === option.value"
        :disabled="state.busy"
        @click="kind = option.value"
      >
        <component :is="option.icon" :size="13" />{{ t(option.label) }}
      </button>
    </div>
    <!-- One height for both, so switching does not make the window jump. -->
    <div class="kind-body">
      <NewLocalForm v-if="kind === 'local'" @state="state = $event" @done="emit('close')" />
      <NewCloudForm v-else @state="state = $event" @done="emit('close')" />
    </div>
    <template #footer>
      <button type="button" class="btn btn-ghost" :disabled="state.busy" @click="emit('close')">{{ t('cancel') }}</button>
      <button
        type="submit"
        :form="kind === 'local' ? 'new-local-form' : 'new-cloud-form'"
        class="btn btn-primary"
        :disabled="!state.ready || state.busy"
      >
        <Loader2 v-if="state.busy" :size="14" class="spin" />
        {{ kind === 'local' ? t('newProjectCreate') : t('newRepoCreate') }}
      </button>
    </template>
  </ModalShell>
</template>

<style scoped>
.kind-switch {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 2px;
  margin-bottom: 14px;
  border-radius: 8px;
  background: var(--color-canvas);
  padding: 3px;
  box-shadow: inset 0 0 0 1px var(--color-border);
}

.kind-option {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 28px;
  border-radius: 6px;
  color: var(--color-muted);
  font-size: 12px;
  font-weight: 600;
  transition: background-color var(--dur-fast) ease, color var(--dur-fast) ease;
}

.kind-option:hover:not(.active) {
  color: var(--color-ink);
}

.kind-option.active {
  background: var(--color-surface-raised);
  color: var(--color-ink);
  box-shadow: 0 1px 2px rgb(0 0 0 / 0.15);
}

.kind-body {
  height: 312px;
}
</style>
