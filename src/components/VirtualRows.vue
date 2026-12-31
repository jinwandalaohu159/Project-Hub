<script setup lang="ts" generic="T">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";

// A long list of equally high rows of which only those in view exist, so its length costs nothing.

/** Rows kept ready beyond each edge, so scrolling never shows a gap. */
const OVERSCAN = 20;

const props = defineProps<{
  items: T[];
  rowHeight: number;
  keyOf: (item: T) => string;
  /** The element that scrolls; the list may start anywhere inside it. */
  scroller: HTMLElement | null;
}>();

const root = ref<HTMLElement | null>(null);
/** The part of the list in view, in pixels from its top. */
const view = ref({ top: 0, height: 0 });

const first = computed(() => {
  const start = Math.floor(view.value.top / props.rowHeight) - OVERSCAN;
  return Math.max(0, Math.min(start, props.items.length - 1));
});
const shown = computed(() => {
  const end = Math.ceil((view.value.top + view.value.height) / props.rowHeight) + OVERSCAN;
  return props.items.slice(first.value, end);
});

function measure() {
  const scroller = props.scroller;
  if (!root.value || !scroller) return;
  const above = scroller.getBoundingClientRect().top - root.value.getBoundingClientRect().top;
  const next = { top: Math.max(0, above), height: scroller.clientHeight };
  if (next.top !== view.value.top || next.height !== view.value.height) view.value = next;
}

// Also reports the first size, and the panel being shown again or resized.
const resize = new ResizeObserver(measure);

function follow(scroller: HTMLElement | null, previous?: HTMLElement | null) {
  previous?.removeEventListener("scroll", measure);
  resize.disconnect();
  if (!scroller) return;
  scroller.addEventListener("scroll", measure, { passive: true });
  resize.observe(scroller);
  measure();
}

onMounted(() => follow(props.scroller));
watch(() => props.scroller, follow);
// A shorter list can leave the scroller further up than it was.
watch(() => props.items.length, measure, { flush: "post" });
onBeforeUnmount(() => follow(null, props.scroller));
</script>

<template>
  <div ref="root" :style="{ height: `${items.length * rowHeight}px` }">
    <div :style="{ transform: `translateY(${first * rowHeight}px)` }">
      <template v-for="item in shown" :key="keyOf(item)">
        <slot :item="item" />
      </template>
    </div>
  </div>
</template>
