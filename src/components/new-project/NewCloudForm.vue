<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Github, Globe, Lock } from "lucide-vue-next";
import { useNewProject } from "../../composables/useNewProject";
import { repoNameProblem } from "../../utils/names";
import { useCloudRepos } from "../../composables/useCloudRepos";
import { useAccount } from "../../composables/useAccount";
import { useI18n } from "../../composables/useI18n";
import { errorText } from "../../utils/errors";

/** A new repository on GitHub, for the signed-in account: its name, who can see it, and how it starts. */
const emit = defineEmits<{ state: [{ ready: boolean; busy: boolean }]; done: [] }>();

const { t } = useI18n();
const { account, requestLogin } = useAccount();
const { repos } = useCloudRepos();
const { createCloud } = useNewProject();

const name = ref("");
const description = ref("");
const isPrivate = ref(true);
const readme = ref(true);
const busy = ref(false);
const failure = ref<string | null>(null);

const trimmed = computed(() => name.value.trim());
const owner = computed(() => account.value?.login ?? "");
const taken = computed(() =>
  repos.value.some((repo) => repo.owner === owner.value && repo.name.toLowerCase() === trimmed.value.toLowerCase()),
);
const problem = computed(() => {
  const code = repoNameProblem(name.value);
  if (code) return errorText(code, t);
  return taken.value ? t("errorRepoNameTaken", { detail: trimmed.value }) : null;
});
const ready = computed(() => !!account.value && !!trimmed.value && !problem.value);

watch(name, () => (failure.value = null));
watch([ready, busy], () => emit("state", { ready: ready.value, busy: busy.value }), { immediate: true });

const visibilities = [
  { value: true, icon: Lock, label: "newRepoPrivate", hint: "newRepoPrivateHint" },
  { value: false, icon: Globe, label: "newRepoPublic", hint: "newRepoPublicHint" },
] as const;

async function submit() {
  if (!ready.value || busy.value) return;
  busy.value = true;
  failure.value = null;
  try {
    await createCloud({ name: trimmed.value, description: description.value, private: isPrivate.value, readme: readme.value });
    emit("done");
  } catch (error) {
    failure.value = errorText(error, t);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div v-if="!account" class="flex h-full flex-col items-center justify-center px-6 text-center">
    <Github :size="22" class="text-muted" />
    <span class="mt-2 font-serif text-[18px] font-semibold text-ink leading-tight">{{ t('cloudSignInTitle') }}</span>
    <p class="mt-2 text-xs leading-5 text-muted">{{ t('newRepoSignInBody') }}</p>
    <button type="button" class="btn btn-primary btn-sm mt-3" @click="requestLogin()">{{ t('cloudSignIn') }}</button>
  </div>
  <form v-else id="new-cloud-form" class="space-y-3" @submit.prevent="submit">
    <label class="block">
      <span class="field-label">{{ t('newRepoName') }}</span>
      <input
        v-model="name"
        data-autofocus
        class="field"
        :class="{ invalid: problem }"
        spellcheck="false"
        :placeholder="t('newRepoNamePlaceholder')"
        :disabled="busy"
      />
    </label>
    <label class="block">
      <span class="field-label">{{ t('newRepoDescription') }}</span>
      <input v-model="description" class="field" :placeholder="t('newRepoDescriptionPlaceholder')" :disabled="busy" />
    </label>
    <div class="grid grid-cols-2 gap-2" role="radiogroup" :aria-label="t('newRepoVisibility')">
      <button
        v-for="option in visibilities"
        :key="String(option.value)"
        type="button"
        role="radio"
        class="visibility"
        :class="{ active: isPrivate === option.value }"
        :aria-checked="isPrivate === option.value"
        :disabled="busy"
        @click="isPrivate = option.value"
      >
        <span class="flex items-center gap-1.5 text-xs font-semibold text-ink">
          <component :is="option.icon" :size="13" />{{ t(option.label) }}
        </span>
        <span class="mt-0.5 block text-[11px] leading-4 text-muted">{{ t(option.hint) }}</span>
      </button>
    </div>
    <label class="flex items-center gap-2 text-xs text-muted cursor-pointer">
      <input v-model="readme" type="checkbox" class="accent-primary" :disabled="busy" />
      {{ t('newRepoReadme') }}
    </label>
    <div class="path-preview" :class="{ empty: !trimmed }">github.com/{{ owner }}/{{ trimmed || t('newRepoNamePlaceholder') }}</div>
    <p v-if="problem || failure" class="text-xs text-error break-all">{{ problem || failure }}</p>
  </form>
</template>

<style scoped>
.visibility {
  border: 1px solid var(--color-border);
  border-radius: 8px;
  background: var(--color-canvas);
  padding: 8px 10px;
  text-align: left;
  transition: border-color var(--dur-fast) ease, background-color var(--dur-fast) ease;
}

.visibility:hover:not(.active) {
  border-color: color-mix(in srgb, var(--color-primary) 35%, var(--color-border));
}

.visibility.active {
  border-color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 9%, var(--color-canvas));
}
</style>
