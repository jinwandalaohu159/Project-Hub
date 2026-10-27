<script setup lang="ts">
import { openUrl } from "@tauri-apps/plugin-opener";
import { ExternalLink, Loader2, Lock } from "lucide-vue-next";
import Tooltip from "../Tooltip.vue";
import CloudLocalButton from "./CloudLocalButton.vue";
import { useCloudView } from "../../composables/useCloudView";
import { useI18n } from "../../composables/useI18n";
import { repoUrl } from "../../utils/githubUrls";
import type { CloudRepo } from "../../types";

/** The version on screen of the selected cloud repository, with ways to its GitHub page and to a
 *  local project (imported now, or the one it already has). */
const props = defineProps<{ repo: CloudRepo }>();

const { t } = useI18n();
const { versions, viewedBranch, viewLoading } = useCloudView();

function openRepo() {
  void openUrl(repoUrl(props.repo, viewedBranch.value));
}
</script>

<template>
  <div class="shrink-0 pl-5 pr-4 pt-2 pb-2 border-b border-border bg-canvas">
    <div class="flex items-start justify-between gap-3">
      <div class="min-w-0">
        <div class="text-xs text-muted mb-1 flex items-center gap-1.5">
          {{ t('currentVersion') }}
          <Loader2 v-if="viewLoading" :size="11" class="spin" />
        </div>
        <div class="flex items-center gap-2 min-w-0">
          <span class="w-2 h-2 rounded-full bg-primary shrink-0"></span>
          <Transition name="fade" mode="out-in">
            <span :key="viewedBranch ?? ''" class="text-base text-ink font-semibold truncate">{{ viewedBranch ?? t('unknown') }}</span>
          </Transition>
        </div>
        <div class="text-xs text-muted truncate mt-1 flex items-center gap-1">
          <Lock v-if="repo.private" :size="11" class="shrink-0" />
          <span class="truncate">{{ repo.full_name }}</span>
        </div>
      </div>
      <div class="flex flex-col items-end gap-1 shrink-0">
        <!-- Nudged right so it lines up with the panel edge. -->
        <div class="flex gap-1.5 translate-x-1.5">
          <CloudLocalButton :repo="repo" />
          <Tooltip :text="t('openOnGithub')" position="bottom">
            <button class="btn btn-secondary btn-sm" @click="openRepo">
              <ExternalLink :size="13" />GitHub
            </button>
          </Tooltip>
        </div>
        <span v-if="versions" class="text-[11px] text-muted">{{ versions.count }} {{ t('versionsUnit') }}</span>
      </div>
    </div>
  </div>
</template>
