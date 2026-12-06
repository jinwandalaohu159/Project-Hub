import { computed, effectScope, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useCloudRepos } from "./useCloudRepos";
import { useCloudView } from "./useCloudView";
import { useI18n } from "./useI18n";
import { errorText } from "../utils/errors";
import { isRename, onRepoRenamed, rekeyRepo } from "../utils/cloudRenames";
import { buildCloudTree } from "../utils/cloudTree";
import { languageForPath } from "../utils/monaco";
import type { FileNode } from "./useFileStore";
import type { CloudFile, CloudTree, CloudTreeEntry } from "../types";

// A record's files and a file's content never change, so what has been read is kept for the session.
const treeCache = new Map<string, { nodes: FileNode[]; entries: Map<string, CloudTreeEntry>; truncated: boolean }>();
const fileCache = new Map<string, CloudFile>();

const nodes = ref<FileNode[]>([]);
const truncated = ref(false);
const treeKey = ref<string | null>(null);
const treeLoading = ref(false);
const treeError = ref<string | null>(null);
const selectedFile = ref<CloudTreeEntry | null>(null);
let entries = new Map<string, CloudTreeEntry>();
let started = false;

// A renamed repository keeps the files read of it, under the new name.
onRepoRenamed((from, to) => rekeyRepo(treeCache, from, to));

/** The files of the cloud version on screen, and the one opened in the content panel. */
export function useCloudFiles() {
  const { t } = useI18n();
  const { selectedRepo } = useCloudRepos();
  const { records } = useCloudView();

  const wantedKey = computed(() => {
    const repo = selectedRepo.value;
    const head = records.value?.head;
    return repo && head ? `${repo.full_name}@${head}` : null;
  });

  /** Reads the files of the record on screen (once per record). */
  async function loadTree() {
    const repo = selectedRepo.value;
    const key = wantedKey.value;
    const head = records.value?.head;
    if (!repo || !key || !head) {
      nodes.value = [];
      treeKey.value = null;
      return;
    }
    if (treeKey.value === key) return;
    const cached = treeCache.get(key);
    if (cached) {
      show(key, cached);
      return;
    }
    treeLoading.value = true;
    treeError.value = null;
    try {
      const tree = await invoke<CloudTree>("cloud_tree", { owner: repo.owner, name: repo.name, commit: head });
      const built = {
        nodes: buildCloudTree(tree.entries),
        entries: new Map(tree.entries.map((entry) => [entry.path, entry])),
        truncated: tree.truncated,
      };
      treeCache.set(key, built);
      if (wantedKey.value === key) show(key, built);
    } catch (error) {
      if (wantedKey.value === key) treeError.value = errorText(error, t);
    } finally {
      if (wantedKey.value === key) treeLoading.value = false;
    }
  }

  function show(key: string, tree: { nodes: FileNode[]; entries: Map<string, CloudTreeEntry>; truncated: boolean }) {
    nodes.value = tree.nodes;
    entries = tree.entries;
    truncated.value = tree.truncated;
    treeKey.value = key;
    treeLoading.value = false;
    // The open file stays open while the other version still has it.
    const open = selectedFile.value && entries.get(selectedFile.value.path);
    selectedFile.value = open ?? null;
  }

  // Kept apart from any component, so they last as long as the app.
  if (!started) {
    started = true;
    effectScope(true).run(() => {
      watch(selectedRepo, (repo, previous) => {
        if (repo?.full_name !== previous?.full_name && !isRename(previous?.full_name, repo?.full_name)) selectedFile.value = null;
      });
      watch(wantedKey, (key) => {
        if (key !== treeKey.value) void loadTree();
      });
    });
  }

  function selectFile(path: string) {
    selectedFile.value = entries.get(path) ?? null;
  }

  /** A file's content, read once per content id. */
  async function readFile(entry: CloudTreeEntry): Promise<CloudFile> {
    const cached = fileCache.get(entry.sha);
    if (cached) return cached;
    const repo = selectedRepo.value;
    if (!repo) throw new Error("no repository");
    const file = await invoke<CloudFile>("cloud_file", { owner: repo.owner, name: repo.name, sha: entry.sha });
    fileCache.set(entry.sha, file);
    return file;
  }

  /** What the content panel shows for `entry`: its text, or why there is none. */
  async function readForDisplay(entry: CloudTreeEntry): Promise<{ text: string; language: string }> {
    try {
      const [file, language] = await Promise.all([readFile(entry), languageForPath(entry.path)]);
      if (file.text !== null) return { text: file.text, language };
      return { text: t(file.too_large ? "cloudFileTooLarge" : "cloudBinaryFile"), language: "plaintext" };
    } catch (error) {
      return { text: t("cloudFileFailed", { error: errorText(error, t) }), language: "plaintext" };
    }
  }

  return { nodes, truncated, treeKey, treeLoading, treeError, selectedFile, loadTree, selectFile, readForDisplay };
}
