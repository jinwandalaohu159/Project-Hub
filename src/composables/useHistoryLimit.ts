import { effectScope, type Ref } from "vue";
import { usePersistentRef } from "./usePersistentRef";

/** The lengths the save history list can be set to. */
export const HISTORY_LIMIT_OPTIONS = [50, 100, 200, 500, 1000] as const;
const DEFAULT_HISTORY_LIMIT = 100;

let limit: Ref<number> | null = null;

/** How many save records the history list shows at most; chosen in the settings, shared by every view. */
export function useHistoryLimit() {
  if (!limit) {
    // Detached from whichever component asks first, so saving keeps working after it unmounts.
    limit = effectScope(true).run(() => usePersistentRef("history-limit", DEFAULT_HISTORY_LIMIT))!;
    if (!(HISTORY_LIMIT_OPTIONS as readonly number[]).includes(limit.value)) limit.value = DEFAULT_HISTORY_LIMIT;
  }
  return { limit, options: HISTORY_LIMIT_OPTIONS };
}
