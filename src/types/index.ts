export interface Project {
  id: string;
  name: string;
  path: string;
  is_git_repo: boolean;
  added_at: string;
  /** The folder no longer exists at `path` (renamed, moved or on another drive). */
  missing: boolean;
}

export interface RelocatedProject {
  id: string;
  name: string;
  old_path: string;
  new_path: string;
}

export interface Branch {
  name: string;
  is_current: boolean;
  last_commit_time: string | null;
  last_commit_message: string | null;
}

export type FileStatus = "Modified" | "Added" | "Deleted" | "Renamed" | "Untracked";

export interface FileDiff {
  path: string;
  status: FileStatus;
  old_path?: string | null;
}

export interface StatusSummary {
  files: FileDiff[];
  total: number;
  truncated: boolean;
}

export interface CommitEntry {
  hash: string;
  message: string;
  body: string;
  author: string;
  time: string | null;
  is_current: boolean;
}

export interface DraftInfo {
  hash: string;
  base: string;
  branch: string;
  time: string | null;
  files: number;
}

export interface VersioningOutcome {
  initialized: boolean;
  initial_version: boolean;
}

export interface DeleteRecordOutcome {
  /** The current record was deleted: files stayed, its changes are now unsaved changes. */
  kept_as_unsaved: boolean;
}

export interface RestoreOutcome {
  draft_saved: boolean;
}

export interface SaveOutcome {
  /** A record was made; false when none of the picked changes was left to save. */
  recorded: boolean;
  /** Picked paths that had no unsaved change. */
  unmatched: string[];
}

export interface RepoState {
  branch: string;
  head: string;
  draft: string | null;
  /** Changes whenever a version, a cloud version or an unsaved version is added, moved or removed. */
  refs: string;
}

/** What the app reports about the watched folder (src-tauri/src/worktree.rs). */
export interface WorktreeChange {
  path: string;
  files: boolean;
  records: boolean;
}

export interface SyncState {
  remote_url: string | null;
  branch: string;
  has_upstream: boolean;
  ahead: number;
  behind: number;
}

/** Result of downloading from the cloud. */
export interface PullOutcome {
  /** Save records that came down; 0 when this computer was already up to date. */
  received: number;
}

export interface GithubAccount {
  login: string;
  id: number;
  name: string | null;
  avatar_url: string | null;
  email: string | null;
}

/** A browser sign-in in progress: the code the user enters at `verification_uri`. */
export interface DeviceCode {
  user_code: string;
  verification_uri: string;
  expires_in: number;
}

export interface RepoInfo {
  full_name: string;
  clone_url: string;
  html_url: string;
  private: boolean;
}

export interface SettingsView {
  author_name: string;
  author_email: string;
  effective_name: string;
  effective_email: string;
  github: GithubAccount | null;
}

export interface McpStatus {
  enabled: boolean;
  port: number;
  running: boolean;
  error: string | null;
  url: string;
  exe_path: string;
}

/** One parameter of an MCP tool, as its JSON schema describes it. */
export interface McpToolParam {
  type?: string;
  description?: string;
  items?: { type?: string };
}

/** A tool as agents get it from `tools/list`. */
export interface McpTool {
  name: string;
  description: string;
  inputSchema: { properties?: Record<string, McpToolParam>; required?: string[] };
  annotations?: { title?: string; readOnlyHint?: boolean };
}

/** The rules that keep files out of versions (see git-service ignore.rs). */
export interface IgnoreRules {
  rules: string[];
  defaults: string[];
  hidden: string[];
  hidden_total: number;
}

export interface IgnoreUpdate {
  added: string[];
  removed: string[];
  unchanged: string[];
  stopped_saving: string[];
}

/** Something that went wrong with one project; `message` is an error code (see utils/errors). */
export interface ProjectIssue {
  project: string;
  message: string;
}

export interface ExportReport {
  exported: number;
  warnings: ProjectIssue[];
}

export interface ImportPreviewItem {
  id: string;
  name: string;
  original_path: string;
  suggested_path: string;
  has_history: boolean;
  has_draft: boolean;
  /** Files outside the version history (local settings such as .env) carried in the package. */
  local_files: number;
  registered: boolean;
}

export interface ImportPreview {
  exported_at: string;
  author_name: string;
  author_email: string;
  projects: ImportPreviewItem[];
}

export type ImportTargetState = "missing" | "empty" | "files" | "repo";

export interface ImportReport {
  imported: string[];
  errors: ProjectIssue[];
}

/** A program project folders can be opened with (see src-tauri/src/openers). */
export interface OpenerView {
  id: string;
  name: string;
  kind: "terminal" | "editor" | "files" | "other";
  program: string;
  custom: boolean;
  hidden: boolean;
}

/** A repository of the signed-in GitHub account, as the cloud view lists it. */
export interface CloudRepo {
  /** GitHub's id for the repository; unlike its name it never changes. */
  id: string;
  full_name: string;
  owner: string;
  name: string;
  description: string | null;
  private: boolean;
  fork: boolean;
  archived: boolean;
  pushed_at: string | null;
  html_url: string;
  /** null while the repository has no record yet. */
  default_branch: string | null;
}

export interface CloudBranch {
  name: string;
  last_commit_message: string | null;
  last_commit_time: string | null;
}

export interface CloudCommit {
  hash: string;
  message: string;
  body: string;
  author: string;
  time: string | null;
}

/** One page of a cloud version's records, newest first. */
export interface CloudRecordPage {
  /** The version's latest record, which its files are read from. */
  head: string | null;
  commits: CloudCommit[];
  total: number;
  /** Where the next page starts; null on the last one. */
  next: string | null;
}

export interface CloudRepoOverview {
  branches: CloudBranch[];
  branch_count: number;
  records: CloudRecordPage;
}

export interface CloudTreeEntry {
  path: string;
  is_dir: boolean;
  size: number | null;
  sha: string;
}

export interface CloudTree {
  entries: CloudTreeEntry[];
  truncated: boolean;
}

export interface CloudFile {
  text: string | null;
  binary: boolean;
  too_large: boolean;
}

/** The folder cloud repositories are imported into. */
export interface ImportDirView {
  path: string;
  /** No folder was chosen: `path` is the default for this computer. */
  is_default: boolean;
}
