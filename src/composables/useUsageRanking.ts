import { effectScope } from "vue";
import { usePersistentRef } from "./usePersistentRef";
import { UsageRanking, type UsageEntries } from "../utils/usageRanking";

/** The lists ordered by use: local projects (by id) and cloud repositories (by owner/name). */
export type RankedList = "projects" | "cloud-repos";

const rankings = new Map<RankedList, UsageRanking>();

/** The use ranking of one list, remembered between runs and shared by every view of the list. */
export function useUsageRanking(list: RankedList): UsageRanking {
  let ranking = rankings.get(list);
  if (!ranking) {
    // Detached from whichever component asks first, so saving keeps working after it unmounts.
    const entries = effectScope(true).run(() => usePersistentRef<UsageEntries>(`usage-${list}`, {}))!;
    if (typeof entries.value !== "object" || entries.value === null || Array.isArray(entries.value)) {
      entries.value = {};
    }
    ranking = new UsageRanking(entries.value);
    rankings.set(list, ranking);
  }
  return ranking;
}
