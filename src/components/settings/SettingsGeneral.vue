<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from '../../composables/useI18n'
import { useTheme } from '../../composables/useTheme'
import { HISTORY_LIMIT_MAX, HISTORY_LIMIT_MIN, useHistoryLimit } from '../../composables/useHistoryLimit'

const { t, locale, setLocale } = useI18n()
const { theme, setTheme } = useTheme()
const { limit: historyLimit, setLimit } = useHistoryLimit()

// Typed freely; taken on Enter or leaving the field, so "1000" does not reload the list at 1, 10 and 100.
const historyLimitText = ref<string | number>(String(historyLimit.value))
watch(historyLimit, (value) => (historyLimitText.value = String(value)))

function commitHistoryLimit() {
  setLimit(historyLimitText.value)
  historyLimitText.value = String(historyLimit.value)
}
</script>

<template>
  <div class="setting-group">
    <label class="setting-label">{{ t('language') }}</label>
    <div class="segmented-options">
      <button
        class="segmented-btn"
        :class="{ active: locale === 'zh' }"
        @click="setLocale('zh')"
      >
        {{ t('chinese') }}
      </button>
      <button
        class="segmented-btn"
        :class="{ active: locale === 'en' }"
        @click="setLocale('en')"
      >
        {{ t('english') }}
      </button>
    </div>
  </div>

  <div class="setting-group">
    <label class="setting-label">{{ t('theme') }}</label>
    <div class="segmented-options">
      <button
        class="segmented-btn"
        :class="{ active: theme === 'dark' }"
        @click="setTheme('dark')"
      >
        {{ t('darkMode') }}
      </button>
      <button
        class="segmented-btn"
        :class="{ active: theme === 'light' }"
        @click="setTheme('light')"
      >
        {{ t('lightMode') }}
      </button>
    </div>
  </div>

  <div class="setting-group">
    <label class="setting-label" for="history-limit">{{ t('historyLimit') }}</label>
    <div class="number-field history-limit-field">
      <input
        id="history-limit"
        v-model="historyLimitText"
        type="number"
        step="1"
        :min="HISTORY_LIMIT_MIN"
        :max="HISTORY_LIMIT_MAX"
        @change="commitHistoryLimit"
        @keydown.enter="($event.target as HTMLInputElement).blur()"
      />
    </div>
  </div>
</template>

<style scoped>
.history-limit-field {
  width: 96px;
}

.history-limit-field input {
  text-align: right;
}

/* The gap goes between the number and the arrows, which stay at the edge. */
.history-limit-field input::-webkit-inner-spin-button {
  margin-left: 8px;
}
</style>
