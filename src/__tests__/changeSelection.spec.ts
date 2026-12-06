import { describe, it, expect } from "vitest";
import { ChangeSelection } from "../utils/changeSelection";

describe("ChangeSelection", () => {
  // Guards: an unticked change being saved anyway, or changes the cut-short list does not show
  // being left out of a save that has everything ticked.
  it("saves all but the unticked changes, counting the ones the list does not show", () => {
    const selection = new ChangeSelection();
    const listed = ["a.txt", "b.txt", "c.txt"];
    expect(selection.request()).toBeNull();

    selection.toggle("b.txt");
    expect(selection.isPicked("b.txt")).toBe(false);
    expect(selection.count(listed, 250)).toBe(249);
    expect(selection.request()).toEqual({ except: ["b.txt"] });
  });

  // Guards: after "untick all", changes nobody ticked again (listed or not) still being saved.
  it("after unticking everything, saves only what is ticked again", () => {
    const selection = new ChangeSelection();
    selection.pickAll(false);
    selection.toggle("c.txt");

    expect(selection.count(["a.txt", "c.txt"], 250)).toBe(1);
    expect(selection.request()).toEqual({ only: ["c.txt"] });
  });

  // Guards: a change saved meanwhile staying unticked and hiding a later change at the same path.
  it("forgets changes that are no longer listed", () => {
    const selection = new ChangeSelection();
    selection.toggle("gone.txt");
    selection.keepListed(["a.txt"]);
    expect(selection.request()).toBeNull();
  });
});
