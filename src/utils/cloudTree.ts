import type { FileNode } from "../composables/useFileStore";
import type { CloudTreeEntry } from "../types";

/** Project Hub's marker for empty folders; the local file tree leaves it out too. */
const KEEP_FILE_NAME = ".project-hub-keep";

/** Turns GitHub's flat list of paths into folders and files, folders first, each by name. */
export function buildCloudTree(entries: CloudTreeEntry[]): FileNode[] {
  const root: FileNode[] = [];
  const folders = new Map<string, FileNode[]>([["", root]]);

  function childrenOf(path: string): FileNode[] {
    const known = folders.get(path);
    if (known) return known;
    // A folder GitHub left out of a cut-short list still holds what is listed inside it.
    const slash = path.lastIndexOf("/");
    const folder: FileNode = { name: path.slice(slash + 1), path, is_dir: true, children: [], is_loaded: true, is_loading: false };
    childrenOf(slash < 0 ? "" : path.slice(0, slash)).push(folder);
    folders.set(path, folder.children);
    return folder.children;
  }

  for (const entry of entries) {
    const slash = entry.path.lastIndexOf("/");
    const name = entry.path.slice(slash + 1);
    if (entry.is_dir) {
      childrenOf(entry.path);
    } else if (name !== KEEP_FILE_NAME) {
      childrenOf(slash < 0 ? "" : entry.path.slice(0, slash)).push({
        name,
        path: entry.path,
        is_dir: false,
        children: [],
        is_loaded: true,
        is_loading: false,
      });
    }
  }

  const sort = (nodes: FileNode[]) => {
    nodes.sort((a, b) => (a.is_dir !== b.is_dir ? (a.is_dir ? -1 : 1) : a.name.localeCompare(b.name)));
    nodes.forEach((node) => sort(node.children));
  };
  sort(root);
  return root;
}
