import { effectScope, type Ref } from "vue";
import { clamp, usePersistentRef } from "./usePersistentRef";

const DEFAULT_HISTORY_LIMIT = 100;
/** Past this the list itself gets slow to show; nobody scrolls that far anyway. */
export const HISTORY_LIMIT_MAX = 5000;
export const HISTORY_LIMIT_MIN = 1;

let limit: Ref<number> | null = null;

/** A whole number within the allowed range, or null when `value` is no number at all. */
function toLimit(value: unknown): number | null {
  if (typeof value === "string" && value.trim() === "") return null;
  const number = Math.round(Number(value));
  return Number.isFinite(number) ? clamp(number, HISTORY_LIMIT_MIN, HISTORY_LIMIT_MAX) : null;
}

/** How many save records the history list shows at most; chosen in the settings, shared by every view. */
export function useHistoryLimit() {
  if (!limit) {
    // Detached from whichever component asks first, so saving keeps working after it unmounts.
    limit = effectScope(true).run(() => usePersistentRef("history-limit", DEFAULT_HISTORY_LIMIT))!;
    limit.value = toLimit(limit.value) ?? DEFAULT_HISTORY_LIMIT;
  }
  const current = limit;

  /** Takes what the user typed; anything that is no number leaves the limit as it is. */
  function setLimit(value: unknown) {
    const next = toLimit(value);
    if (next !== null) current.value = next;
  }

  return { limit: current, setLimit };
}
