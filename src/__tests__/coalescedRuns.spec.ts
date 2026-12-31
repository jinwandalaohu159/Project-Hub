import { describe, expect, it } from "vitest";
import { createCoalescedRuns } from "../utils/coalescedRuns";

describe("coalesced reloads", () => {
  // Guards: changes to a big project arriving faster than it can be read, piling up reloads without
  // end; and the opposite, the last change never being read.
  it("answers a burst with one more run that sees the latest state", async () => {
    const run = createCoalescedRuns();
    const seen: number[] = [];
    let state = 1;
    const releases: (() => void)[] = [];
    const load = async () => {
      const read = state;
      await new Promise<void>((resolve) => releases.push(resolve));
      seen.push(read);
    };
    const first = run("p", load);
    state = 2;
    void run("p", load);
    state = 3;
    const last = run("p", load);
    expect(releases).toHaveLength(1);

    // Another project does not wait for this one.
    let otherRan = false;
    await run("other", async () => void (otherRan = true));
    expect(otherRan).toBe(true);

    releases[0]();
    await new Promise((resolve) => setTimeout(resolve));
    releases[1]();
    await Promise.all([first, last]);
    expect(seen).toEqual([1, 3]);
  });

  it("runs again after a failure", async () => {
    const run = createCoalescedRuns();
    await expect(run("p", () => Promise.reject(new Error("x")))).rejects.toThrow("x");
    let ran = false;
    await run("p", async () => void (ran = true));
    expect(ran).toBe(true);
  });
});
