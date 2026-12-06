import { effectScope, type Ref } from "vue";
import { usePersistentRef } from "./usePersistentRef";

let collapsed: Ref<boolean> | null = null;

/** The content panel on the right: whether it is folded away, and bringing it back for a file. */
export function useCodePanel() {
  // Detached from whichever component asks first, so it lasts as long as the app.
  collapsed ??= effectScope(true).run(() => usePersistentRef("right-collapsed", false))!;
  const state = collapsed;
  return {
    collapsed: state,
    reveal: () => {
      state.value = false;
    },
  };
}
