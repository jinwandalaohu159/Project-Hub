import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useI18n } from "./useI18n";
import { useToast } from "./useToast";
import { errorText } from "../utils/errors";
import { isTauri } from "../utils/env";

export interface ClaudeCodeStatus {
  /** Where `claude` is; null when it is not installed. */
  cli: string | null;
  /** Claude Code is already set up for this server, at its current address. */
  connected: boolean;
}

const status = ref<ClaudeCodeStatus | null>(null);
const connecting = ref(false);

/** Setting Claude Code up for Project Hub's MCP server with one click, instead of in a terminal. */
export function useClaudeCode() {
  const { t } = useI18n();
  const toast = useToast();

  async function refresh() {
    if (!isTauri()) return;
    status.value = await invoke<ClaudeCodeStatus>("get_claude_code_status").catch(() => status.value);
  }

  async function connect() {
    if (connecting.value) return;
    connecting.value = true;
    try {
      status.value = await invoke<ClaudeCodeStatus>("connect_claude_code");
      toast.success(t("mcpClaudeConnectedToast"), { detail: t("mcpClaudeConnectedDetail") });
    } catch (error) {
      toast.error(t("mcpClaudeConnectFailed"), { detail: errorText(error, t) });
    } finally {
      connecting.value = false;
    }
  }

  return { status, connecting, refresh, connect };
}
