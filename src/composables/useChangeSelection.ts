import { reactive } from "vue";
import { ChangeSelection } from "../utils/changeSelection";

// Per project, so switching away and back keeps what was ticked.
const selections = new Map<string, ChangeSelection>();

/** The unsaved changes picked for the next save of `projectId` (reactive). */
export function changeSelectionFor(projectId: string): ChangeSelection {
  let selection = selections.get(projectId);
  if (!selection) {
    selection = reactive(new ChangeSelection()) as ChangeSelection;
    selections.set(projectId, selection);
  }
  return selection;
}
