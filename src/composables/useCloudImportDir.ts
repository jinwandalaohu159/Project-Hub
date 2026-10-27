import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { ImportDirView } from "../types";

/** The folder cloud repositories are put in (chosen in the settings, or this computer's default). */
const importDir = ref<ImportDirView | null>(null);

/** The setting for where cloud repositories are imported to. */
export function useCloudImportDir() {
  async function loadImportDir() {
    importDir.value = await invoke<ImportDirView>("get_cloud_import_dir");
    return importDir.value;
  }

  /** null goes back to the default for this computer. */
  async function setImportDir(path: string | null) {
    importDir.value = await invoke<ImportDirView>("set_cloud_import_dir", { path });
  }

  return { importDir, loadImportDir, setImportDir };
}
