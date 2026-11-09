/** Names the app makes things with, checked as they are typed (the backend checks them again). */

/** Characters no system accepts in a folder name (Windows is the strictest). */
const FOLDER_NAME_INVALID = /[\\/:*?"<>|]/;
/** GitHub takes these as they are; anything else it would quietly turn into "-". */
const REPO_NAME = /^[A-Za-z0-9._-]{1,100}$/;

/** Why `name` cannot be a new folder's name; null when it can (an empty name is just not ready). */
export function folderNameProblem(name: string): "NAME_INVALID_CHARS" | null {
  const trimmed = name.trim();
  if (!trimmed) return null;
  return FOLDER_NAME_INVALID.test(trimmed) || trimmed === "." || trimmed === ".." ? "NAME_INVALID_CHARS" : null;
}

/** Why `name` cannot be a repository's name; null when it can. */
export function repoNameProblem(name: string): "REPO_NAME_INVALID" | null {
  const trimmed = name.trim();
  if (!trimmed) return null;
  return REPO_NAME.test(trimmed) && trimmed !== "." && trimmed !== ".." ? null : "REPO_NAME_INVALID";
}
