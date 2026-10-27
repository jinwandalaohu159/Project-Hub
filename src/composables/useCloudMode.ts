import { computed, effectScope, watch, type Ref } from "vue";
import { usePersistentRef } from "./usePersistentRef";
import { useAccount } from "./useAccount";
import { useCloudRepos } from "./useCloudRepos";
import { useCloudView } from "./useCloudView";

/** The project panel shows the projects on this computer, or the GitHub account's repositories. */
export type ProjectMode = "local" | "cloud";

let mode: Ref<ProjectMode> | null = null;
let started = false;

/** Whether the app shows local projects or the cloud, and switching between them. */
export function useCloudMode() {
  const { account, requestLogin } = useAccount();
  const { hasFreshList, loadRepos, forgetRepos } = useCloudRepos();
  const { loadView, forgetView } = useCloudView();
  mode ??= usePersistentRef<ProjectMode>("project-mode", "local");
  const currentMode = mode;

  const isCloud = computed(() => currentMode.value === "cloud");

  // Another account sees other repositories. Kept apart from any component, so it lasts as long as the app.
  if (!started) {
    started = true;
    effectScope(true).run(() => {
      watch(
        () => account.value?.login ?? null,
        (login, previous) => {
          if (login === previous) return;
          forgetRepos(previous !== null);
          forgetView();
          if (login && currentMode.value === "cloud") void loadRepos();
        },
      );
    });
  }

  /** Fills the cloud view when it is first shown, or brings it up to date. */
  function start() {
    if (!hasFreshList()) void loadRepos();
    else void loadView();
  }

  /** Switches the panel; the cloud needs a GitHub sign-in first. */
  async function setMode(next: ProjectMode) {
    if (next === "cloud" && !(await requestLogin())) return;
    currentMode.value = next;
    if (next === "cloud") start();
  }

  return { mode: currentMode, isCloud, setMode, start };
}
