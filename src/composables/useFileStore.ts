import { computed, ref } from "vue";
import type { Project } from "../types";
import { basename, dirname, isChildPath, joinPath, pathDepth, replacePathPrefix, samePath } from "../utils/path";
import { compareEntries, findNode } from "../utils/fileTree";
import { useProjectData } from "./useProjectData";
import { useProjectFolders } from "./useProjectFolders";

export interface FileNode {
  name: string;
  path: string;
  is_dir: boolean;
  children: FileNode[];
  is_loaded: boolean;
  is_loading: boolean;
}

// The project's top-level files: its last known tree at once, then the fresh one.
const fileTrees = useProjectData<FileNode[]>("file-tree", () => []);
const fileTree = fileTrees.data;
/** The project whose files are shown; a change re-keys the tree so it eases in. */
const fileTreeProjectId = fileTrees.projectId;
const selectedFilePath = ref<string | null>(null);
const currentProject = ref<Project | null>(null);
const loadingFileTree = ref(false);
const fileTreeError = ref<string | null>(null);
/** Right after a switch the tree shown can still be the previous project's. */
const showingOtherProject = computed(
  () => !!currentProject.value && fileTreeProjectId.value !== currentProject.value.id,
);
/** The previous project's tree, still shown (dimmed, not clickable) while the new one loads. */
const fileTreeStale = computed(() => showingOtherProject.value && fileTree.value.length > 0);
/** Nothing to show yet for the new project: better blank than a wrong "empty project". */
const fileTreeAwaiting = computed(() => showingOtherProject.value && fileTree.value.length === 0);
/** A quick load never flashes "Loading"; only a slow one replaces the tree with it. */
const LOADING_HINT_DELAY_MS = 250;

const IGNORED_DIRS = new Set([".git", "node_modules", ".DS_Store", "__pycache__", ".vscode", "dist", "target"]);
const KEEP_FILE_NAME = ".project-hub-keep";
const IGNORED_FILES = new Set([KEEP_FILE_NAME]);
const INVALID_WINDOWS_NAME_CHARS = /[\\/:*?"<>|]/;

function validateEntryName(name: string) {
  if (!name.trim()) throw new Error("NAME_EMPTY");
  if (name !== name.trim()) throw new Error("NAME_SPACES");
  if (INVALID_WINDOWS_NAME_CHARS.test(name)) {
    throw new Error("NAME_INVALID_CHARS");
  }
}

export function useFileStore() {
  async function loadFileTree(project: Project | null, options: { showLoading?: boolean } = {}) {
    const showLoading = options.showLoading ?? true;
    if (!project) {
      fileTrees.clear();
      selectedFilePath.value = null;
      currentProject.value = null;
      loadingFileTree.value = false;
      fileTreeError.value = null;
      return;
    }
    currentProject.value = project;
    fileTreeError.value = null;
    if (project.missing) {
      // The project panel says the folder is gone and offers to find it.
      fileTrees.show(project.id, []);
      loadingFileTree.value = false;
      return;
    }

    // A project seen before shows its last tree at once; otherwise the previous project's tree
    // stays, dimmed, until this one is read.
    const shown = fileTrees.restore(project.id);
    const loadingHint =
      showLoading && !shown ? setTimeout(() => (loadingFileTree.value = true), LOADING_HINT_DELAY_MS) : null;

    try {
      const entries = await readDirEntries(project.path);
      if (currentProject.value?.id !== project.id) return;
      fileTrees.update(project.id, entries);
    } catch (error) {
      if (currentProject.value?.id !== project.id) return;
      if (await folderGone(project)) return;
      fileTrees.show(project.id, []);
      fileTreeError.value = error instanceof Error ? error.message : String(error);
    } finally {
      if (loadingHint) clearTimeout(loadingHint);
      if (currentProject.value?.id === project.id) loadingFileTree.value = false;
    }
  }

  /**
   * The project's folder is no longer where it was (renamed or moved outside the app): the project
   * store looks for it by the marker inside it, so this is no error to show.
   */
  async function folderGone(project: Project): Promise<boolean> {
    const { exists } = await import("@tauri-apps/plugin-fs");
    if (await exists(project.path).catch(() => true)) return false;
    void useProjectFolders().followMovedFolder();
    return true;
  }

  /** The project's folder now is `project.path` (it was `oldRoot`): the tree and open file follow. */
  function followProjectFolder(project: Project, oldRoot: string) {
    const rebase = (nodes: FileNode[]) => {
      for (const node of nodes) {
        node.path = replacePathPrefix(node.path, oldRoot, project.path);
        rebase(node.children);
      }
    };
    if (fileTreeProjectId.value === project.id) {
      rebase(fileTree.value);
      fileTrees.update(project.id, [...fileTree.value]);
    }
    if (currentProject.value?.id === project.id) currentProject.value = project;
    if (selectedFilePath.value) selectedFilePath.value = replacePathPrefix(selectedFilePath.value, oldRoot, project.path);
  }

  async function readDirEntries(dirPath: string): Promise<FileNode[]> {
    const { readDir: tauriReadDir } = await import("@tauri-apps/plugin-fs");
    const nodes: FileNode[] = [];
    for (const entry of await tauriReadDir(dirPath)) {
      if (IGNORED_DIRS.has(entry.name)) continue;
      if (!entry.isDirectory && IGNORED_FILES.has(entry.name)) continue;
      nodes.push({
        name: entry.name,
        path: `${dirPath}/${entry.name}`,
        is_dir: entry.isDirectory,
        children: [],
        is_loaded: !entry.isDirectory,
        is_loading: false,
      });
    }
    nodes.sort(compareEntries);
    return nodes;
  }

  async function loadDirectory(path: string) {
    const node = findNode(fileTree.value, path);
    if (!node || !node.is_dir || node.is_loading) return;
    node.is_loading = true;
    try {
      node.children = mergeEntries(node.children, await readDirEntries(path));
      node.is_loaded = true;
    } catch {
      node.children = [];
      node.is_loaded = false;
    } finally {
      node.is_loading = false;
    }
  }

  async function refreshFileTree(expandedDirs: Iterable<string> = []) {
    const project = currentProject.value;
    if (!project) return;

    fileTreeError.value = null;
    const folders = [...expandedDirs].sort((a, b) => pathDepth(a) - pathDepth(b));
    // Read side by side; an open folder that is gone reads as null.
    const reading = folders.map((dir) => readDirEntries(dir).catch(() => null));
    let topLevel: FileNode[];
    try {
      topLevel = await readDirEntries(project.path);
    } catch (error) {
      if (currentProject.value?.id !== project.id || (await folderGone(project))) return;
      fileTreeError.value = error instanceof Error ? error.message : String(error);
      return;
    }
    const contents = await Promise.all(reading);
    // Switched meanwhile: the tree on screen is another project's.
    if (currentProject.value?.path !== project.path || fileTreeProjectId.value !== project.id) return;

    fileTree.value = mergeEntries(fileTree.value, topLevel);
    folders.forEach((dir, i) => {
      const node = findNode(fileTree.value, dir);
      if (!node?.is_dir) return;
      const entries = contents[i];
      node.children = entries ? mergeEntries(node.children, entries) : [];
      node.is_loaded = entries !== null;
    });
  }

  /** `fresh`, with the nodes already shown kept as they are (their open subfolders included). */
  function mergeEntries(shown: FileNode[], fresh: FileNode[]): FileNode[] {
    const known = new Map(shown.map((node) => [node.path, node]));
    return fresh.map((entry) => {
      const node = known.get(entry.path);
      return node && node.is_dir === entry.is_dir ? node : entry;
    });
  }

  function selectFile(path: string) {
    selectedFilePath.value = path;
  }

  function clearSelection() {
    selectedFilePath.value = null;
  }

  async function syncDirectoryMarker(dirPath: string) {
    try {
      const { exists, readDir, remove, writeTextFile } = await import("@tauri-apps/plugin-fs");
      const markerPath = joinPath(dirPath, KEEP_FILE_NAME);
      const entries = await readDir(dirPath);
      const hasVersionableEntry = entries.some((entry) => {
        if (entry.name === KEEP_FILE_NAME) return false;
        if (entry.isDirectory && IGNORED_DIRS.has(entry.name)) return false;
        return true;
      });

      if (!hasVersionableEntry && currentProject.value && samePath(dirPath, currentProject.value.path)) {
        if (await exists(markerPath)) await remove(markerPath);
        return;
      }

      if (hasVersionableEntry) {
        if (await exists(markerPath)) await remove(markerPath);
        return;
      }

      if (!(await exists(markerPath))) {
        await writeTextFile(markerPath, "Project Hub keeps this empty folder in versions.\n", { createNew: true });
      }
    } catch {
      // Saving can still fall back to the backend empty-folder scan when marker maintenance fails.
    }
  }

  async function createFile(parentPath: string, name: string): Promise<string> {
    validateEntryName(name);
    const newPath = joinPath(parentPath, name);
    const { exists, writeTextFile } = await import("@tauri-apps/plugin-fs");
    if (await exists(newPath)) throw new Error("NAME_TAKEN");
    await writeTextFile(newPath, "", { createNew: true });
    await syncDirectoryMarker(parentPath);
    selectedFilePath.value = newPath;
    return newPath;
  }

  async function createDirectory(parentPath: string, name: string): Promise<string> {
    validateEntryName(name);
    const newPath = joinPath(parentPath, name);
    const { exists, mkdir } = await import("@tauri-apps/plugin-fs");
    if (await exists(newPath)) throw new Error("NAME_TAKEN");
    await mkdir(newPath);
    await syncDirectoryMarker(newPath);
    await syncDirectoryMarker(parentPath);
    return newPath;
  }

  async function renamePath(path: string, newName: string): Promise<string> {
    validateEntryName(newName);
    const parentPath = dirname(path);
    const newPath = joinPath(parentPath, newName);
    if (newPath === path) return newPath;

    const { exists, rename } = await import("@tauri-apps/plugin-fs");
    // Windows paths are case-insensitive: "readme.md" -> "README.md" must go through a temporary name.
    const caseOnly = newPath.toLowerCase() === path.toLowerCase();
    if (!caseOnly && (await exists(newPath))) throw new Error("NAME_TAKEN");
    if (caseOnly) {
      const temporary = `${path}.ph-rename-${Date.now()}`;
      await rename(path, temporary);
      await rename(temporary, newPath);
    } else {
      await rename(path, newPath);
    }
    await syncDirectoryMarker(parentPath);

    if (selectedFilePath.value) {
      selectedFilePath.value = replacePathPrefix(selectedFilePath.value, path, newPath);
    }

    return newPath;
  }

  async function movePath(path: string, targetDirectoryPath: string): Promise<string> {
    if (path === targetDirectoryPath) throw new Error("MOVE_INTO_SELF");
    if (isChildPath(targetDirectoryPath, path)) throw new Error("MOVE_INTO_CHILD");

    const name = basename(path);
    const currentParentPath = dirname(path);
    const newPath = joinPath(targetDirectoryPath, name);
    if (currentParentPath === targetDirectoryPath || newPath === path) return path;

    const { exists, rename } = await import("@tauri-apps/plugin-fs");
    if (await exists(newPath)) throw new Error("NAME_TAKEN");
    await rename(path, newPath);
    await syncDirectoryMarker(currentParentPath);
    await syncDirectoryMarker(targetDirectoryPath);

    if (selectedFilePath.value) {
      selectedFilePath.value = replacePathPrefix(selectedFilePath.value, path, newPath);
    }

    return newPath;
  }

  async function deletePath(path: string) {
    const parentPath = dirname(path);
    const { remove } = await import("@tauri-apps/plugin-fs");
    await remove(path, { recursive: true });
    await syncDirectoryMarker(parentPath);

    if (selectedFilePath.value === path) {
      selectedFilePath.value = null;
    } else if (selectedFilePath.value && isChildPath(selectedFilePath.value, path)) {
      selectedFilePath.value = null;
    }
  }

  return {
    fileTree,
    selectedFilePath,
    currentProject,
    loadingFileTree,
    fileTreeError,
    fileTreeProjectId,
    fileTreeStale,
    fileTreeAwaiting,
    loadFileTree,
    followProjectFolder,
    loadDirectory,
    refreshFileTree,
    selectFile,
    clearSelection,
    createFile,
    createDirectory,
    renamePath,
    movePath,
    deletePath,
  };
}
