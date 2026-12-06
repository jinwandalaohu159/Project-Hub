import { describe, it, expect } from "vitest";
import { UsageRanking, type UsageEntries } from "../utils/usageRanking";

const DAY = 86_400_000;
const keyOf = (item: string) => item;

describe("UsageRanking", () => {
  // Guards: often-opened items not coming first, or unused ones losing their own order.
  it("puts the most used first and keeps the order of the never opened", () => {
    const ranking = new UsageRanking({});
    const now = 1_000 * DAY;
    ranking.record("c", now);
    ranking.record("c", now);
    ranking.record("b", now);

    expect(ranking.sort(["a", "b", "c", "d"], keyOf, now)).toEqual(["c", "b", "a", "d"]);
  });

  // Guards: something used a lot long ago staying ahead of what is used now.
  it("lets old use fade so recent use wins", () => {
    const ranking = new UsageRanking({});
    const longAgo = 1_000 * DAY;
    for (let i = 0; i < 6; i++) ranking.record("old", longAgo);
    const now = longAgo + 30 * DAY;
    ranking.record("new", now);
    ranking.record("new", now);

    expect(ranking.sort(["old", "new"], keyOf, now)).toEqual(["new", "old"]);
  });

  // Guards: a renamed repository dropping back to the end of the list.
  it("keeps an item's place when it is renamed", () => {
    const entries: UsageEntries = {};
    const ranking = new UsageRanking(entries);
    ranking.record("me/old", 0);
    ranking.rename("me/old", "me/new");

    expect(entries["me/old"]).toBeUndefined();
    expect(ranking.sort(["me/other", "me/new"], keyOf, 0)).toEqual(["me/new", "me/other"]);
  });
});
