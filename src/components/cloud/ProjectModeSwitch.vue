<script setup lang="ts">
import { Cloud, HardDrive } from "lucide-vue-next";
import { useCloudMode, type ProjectMode } from "../../composables/useCloudMode";
import { useI18n, type TranslationKey } from "../../composables/useI18n";

/** Switches the project panel between this computer's projects and the GitHub account's repositories. */
const { t } = useI18n();
const { mode, setMode } = useCloudMode();

const options: { value: ProjectMode; label: TranslationKey; icon: typeof Cloud }[] = [
  { value: "local", label: "projectModeLocal", icon: HardDrive },
  { value: "cloud", label: "projectModeCloud", icon: Cloud },
];
</script>

<template>
  <div class="mode-switch" role="tablist" :aria-label="t('projectModeHint')">
    <button
      v-for="option in options"
      :key="option.value"
      role="tab"
      class="mode-option"
      :class="{ active: mode === option.value }"
      :aria-selected="mode === option.value"
      @click="setMode(option.value)"
    >
      <component :is="option.icon" :size="12" />
      {{ t(option.label) }}
    </button>
  </div>
</template>

<style scoped>
.mode-switch {
  display: inline-flex;
  flex: none;
  gap: 2px;
  border-radius: 6px;
  background: var(--color-canvas);
  padding: 2px;
  box-shadow: inset 0 0 0 1px var(--color-border);
}

.mode-option {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 20px;
  border-radius: 4px;
  padding: 0 8px;
  color: var(--color-muted);
  font-size: 11px;
  font-weight: 600;
  transition: background-color var(--dur-fast) ease, color var(--dur-fast) ease;
}

.mode-option:hover:not(.active) {
  color: var(--color-ink);
}

.mode-option.active {
  background: var(--color-surface-raised);
  color: var(--color-ink);
  box-shadow: 0 1px 2px rgb(0 0 0 / 0.15);
}
</style>
