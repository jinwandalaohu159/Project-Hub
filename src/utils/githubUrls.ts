import type { CloudRepo } from "../types";

/** Pages on github.com for what the cloud view shows. */

const segments = (path: string) => path.split("/").map(encodeURIComponent).join("/");

/** The repository, at `branch` when given. */
export function repoUrl(repo: CloudRepo, branch: string | null): string {
  return branch ? `${repo.html_url}/tree/${encodeURIComponent(branch)}` : repo.html_url;
}

export function fileUrl(repo: CloudRepo, branch: string, path: string): string {
  return `${repo.html_url}/blob/${encodeURIComponent(branch)}/${segments(path)}`;
}

export function commitUrl(repo: CloudRepo, hash: string): string {
  return `${repo.html_url}/commit/${hash}`;
}
