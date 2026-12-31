<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "../composables/useI18n";
import ContextMenu from "./ContextMenu.vue";

// Right-clicking text: cut, copy, paste and select all, in the app's own menu, for every text field
// and any selected text. Elements with a menu of their own come first.

type TextField = HTMLInputElement | HTMLTextAreaElement;

const TEXT_INPUTS = new Set(["text", "search", "url", "email", "tel", "password", "number"]);

const { t } = useI18n();
const menu = ref<{ x: number; y: number; field: TextField | null; selected: boolean; editable: boolean } | null>(null);

function textFieldAt(target: Element): TextField | null {
  const field = target.closest("input, textarea");
  if (field instanceof HTMLTextAreaElement) return field.disabled ? null : field;
  if (field instanceof HTMLInputElement && TEXT_INPUTS.has(field.type)) return field.disabled ? null : field;
  return null;
}

function hasSelection(field: TextField | null, target: Element): boolean {
  // Number and email fields do not tell (null); offering to copy then does no harm.
  if (field) return field.selectionStart === null || field.selectionStart !== field.selectionEnd;
  const selection = window.getSelection();
  return !!selection && !selection.isCollapsed && selection.containsNode(target, true);
}

function open(event: MouseEvent) {
  const target = event.target;
  // The code editor brings its own menu.
  if (event.defaultPrevented || !(target instanceof Element) || target.closest(".monaco-editor")) return;
  const field = textFieldAt(target);
  const selected = hasSelection(field, target);
  menu.value =
    field || selected ? { x: event.clientX, y: event.clientY, field, selected, editable: !!field && !field.readOnly } : null;
}

/** Through the browser's editing commands, so undo works and the field reports the change. */
function run(command: "cut" | "copy" | "selectAll") {
  menu.value?.field?.focus();
  menu.value = null;
  document.execCommand(command);
}

async function paste() {
  const field = menu.value?.field;
  menu.value = null;
  const text = await navigator.clipboard.readText().catch(() => "");
  if (!field || !text) return;
  field.focus();
  document.execCommand("insertText", false, text);
}

onMounted(() => document.addEventListener("contextmenu", open));
onBeforeUnmount(() => document.removeEventListener("contextmenu", open));
</script>

<template>
  <ContextMenu :at="menu" :min-width="140" @close="menu = null">
    <!-- Pressing an entry must not take the focus, and with it the selection, from the text. -->
    <div v-if="menu" @mousedown.prevent>
      <button v-if="menu.editable" class="menu-item" :disabled="!menu.selected" @click="run('cut')">{{ t('cut') }}</button>
      <button class="menu-item" :disabled="!menu.selected" @click="run('copy')">{{ t('copy') }}</button>
      <button v-if="menu.editable" class="menu-item" @click="paste">{{ t('paste') }}</button>
      <button v-if="menu.field" class="menu-item" @click="run('selectAll')">{{ t('selectAll') }}</button>
    </div>
  </ContextMenu>
</template>
