import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import FileTreeList from "../components/file-tree/FileTreeList.vue";
import type { FileNode } from "../composables/useFileStore";

const file = (path: string): FileNode => ({
  name: path.split("/").pop()!, path, is_dir: false, children: [], is_loaded: true, is_loading: false,
});

/** A scrolling element 240 pixels high; happy-dom itself lays nothing out. */
function scrollerOf(scrolled: () => number) {
  const scroller = document.createElement("div");
  Object.defineProperty(scroller, "clientHeight", { value: 240 });
  scroller.getBoundingClientRect = () => ({ top: 0 }) as DOMRect;
  return { scroller, place: (list: Element) => (list.getBoundingClientRect = () => ({ top: -scrolled() }) as DOMRect) };
}

describe("file tree of a big folder", () => {
  // Guards: a folder of thousands freezing the window because every row is drawn, and rows missing
  // or misplaced after scrolling.
  it("draws only the rows in view, wherever it is scrolled", async () => {
    const folder: FileNode = { ...file("/p/big"), is_dir: true, children: Array.from({ length: 5000 }, (_, i) => file(`/p/big/f${i}`)) };
    let scrolled = 0;
    const { scroller, place } = scrollerOf(() => scrolled);
    const wrapper = mount(FileTreeList, {
      props: { nodes: [folder, file("/p/last")], expandedDirs: new Set(["/p/big"]), scroller, selectedPath: null, activePath: null },
    });
    place(wrapper.element);
    const names = () => wrapper.findAll("[data-file-tree-node]").map((row) => row.text());

    expect(names().slice(0, 2)).toEqual(["big", "f0"]);
    expect(names().length).toBeLessThan(80);

    scrolled = 1000 * 24;
    scroller.dispatchEvent(new Event("scroll"));
    await wrapper.vm.$nextTick();
    expect(names()).toContain("f999");
    expect(names()).toContain("f1009");
    expect(names().length).toBeLessThan(80);

    // Closing the folder leaves the rest in view although the list was scrolled far down.
    scrolled = 0;
    await wrapper.setProps({ expandedDirs: new Set<string>() });
    expect(names()).toEqual(["big", "last"]);

    await wrapper.findAll("[data-file-tree-node]")[1].trigger("click");
    expect(wrapper.emitted("selectFile")).toEqual([["/p/last"]]);
  });
});
