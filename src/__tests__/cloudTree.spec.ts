import { describe, it, expect } from "vitest";
import { buildCloudTree } from "../utils/cloudTree";
import type { CloudTreeEntry } from "../types";

const entry = (path: string, is_dir = false): CloudTreeEntry => ({ path, is_dir, size: is_dir ? null : 1, sha: path });

describe("the cloud file tree", () => {
  it("nests paths, lists folders first by name and leaves out empty-folder markers", () => {
    const tree = buildCloudTree([
      entry("README.md"),
      entry("src", true),
      entry("src/main.ts"),
      entry("src/app", true),
      entry("src/app/App.vue"),
      entry("assets", true),
      entry("assets/.project-hub-keep"),
      entry("b.txt"),
    ]);
    expect(tree.map((node) => node.name)).toEqual(["assets", "src", "b.txt", "README.md"]);
    expect(tree[0].children).toEqual([]);
    expect(tree[1].children.map((node) => node.path)).toEqual(["src/app", "src/main.ts"]);
    expect(tree[1].children[0].children[0].path).toBe("src/app/App.vue");
  });

  it("keeps files whose folder a cut-short list left out", () => {
    const tree = buildCloudTree([entry("deep/inner/file.rs")]);
    expect(tree[0].path).toBe("deep");
    expect(tree[0].children[0].children[0].name).toBe("file.rs");
  });
});
