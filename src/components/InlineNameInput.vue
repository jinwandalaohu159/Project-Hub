<script setup lang="ts">
import { onMounted, ref } from "vue";

/**
 * A name edited where it is shown: opens with the name selected; Enter or clicking elsewhere keeps
 * the new one, Escape gives up.
 */
const props = defineProps<{ value: string }>();
const emit = defineEmits<{ submit: [name: string]; cancel: [] }>();

const text = ref(props.value);
const input = ref<HTMLInputElement | null>(null);
let done = false;

onMounted(() => {
  input.value?.focus();
  input.value?.select();
});

function finish(keep: boolean) {
  if (done) return;
  done = true;
  const name = text.value.trim();
  if (keep && name && name !== props.value) emit("submit", name);
  else emit("cancel");
}
</script>

<template>
  <input
    ref="input"
    v-model="text"
    class="inline-name"
    spellcheck="false"
    @click.stop
    @dblclick.stop
    @keydown.enter.prevent="finish(true)"
    @keydown.esc.prevent.stop="finish(false)"
    @blur="finish(true)"
  />
</template>

<style scoped>
.inline-name {
  width: 100%;
  min-width: 0;
  height: 22px;
  margin: -1px 0;
  border: 1px solid var(--color-primary);
  border-radius: 4px;
  background: var(--color-canvas);
  padding: 0 6px;
  color: var(--color-ink);
  font-size: 13px;
  outline: none;
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-primary) 25%, transparent);
}
</style>
