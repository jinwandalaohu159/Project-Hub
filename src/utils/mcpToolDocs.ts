import type { TranslationKey } from "../composables/useI18n";
import { dirname, joinPath } from "./path";

type Translate = (key: TranslationKey) => string;

/** What examples are made of: a real project folder and GitHub repository when there are some. */
export interface ExampleContext {
  project: string;
  repo: string;
}

/**
 * What the settings page explains about each MCP tool, in the user's language. The tools
 * themselves (names, parameters, read-only or not) come from the backend; a tool without an
 * entry here still shows, with the backend's English text.
 */
export interface McpToolDoc {
  group: McpToolGroup;
  summary: TranslationKey;
  returns: TranslationKey;
  params?: Record<string, TranslationKey>;
  /** The arguments of an example call. */
  example: (context: ExampleContext, t: Translate) => Record<string, unknown>;
  /** For tools that change something and so are never tried here. */
  sampleResult?: (t: Translate) => string;
}

export type McpToolGroup = "projects" | "records" | "versions" | "ignore" | "sync" | "repos" | "release";

/** The groups, in the order the backend lists their tools. */
export const MCP_TOOL_GROUPS: { id: McpToolGroup; title: TranslationKey }[] = [
  { id: "projects", title: "mcpGroupProjects" },
  { id: "records", title: "mcpGroupRecords" },
  { id: "versions", title: "mcpGroupVersions" },
  { id: "ignore", title: "mcpGroupIgnore" },
  { id: "sync", title: "mcpGroupSync" },
  { id: "repos", title: "mcpGroupRepos" },
  { id: "release", title: "mcpGroupRelease" },
];

const PROJECT: Record<string, TranslationKey> = { project: "mcpParamProject" };
const REPO: Record<string, TranslationKey> = { repo: "mcpParamRepo" };
const json = (value: unknown) => JSON.stringify(value, null, 2);

export const MCP_TOOL_DOCS: Record<string, McpToolDoc> = {
  list_projects: {
    group: "projects",
    summary: "mcpToolListProjects",
    returns: "mcpReturnsListProjects",
    example: () => ({}),
  },
  add_project: {
    group: "projects",
    summary: "mcpToolAddProject",
    returns: "mcpReturnsAddProject",
    params: { path: "mcpParamFolderToAdd" },
    example: ({ project }) => ({ path: joinPath(dirname(project), "new-app") }),
    sampleResult: () =>
      json({ added: true, project: "new-app", path: "D:/Projects/new-app", versioning_switched_on: true, first_record_saved: true }),
  },
  create_project: {
    group: "projects",
    summary: "mcpToolCreateProject",
    returns: "mcpReturnsCreateProject",
    params: {
      name: "mcpParamNewFolderName",
      location: "mcpParamProjectLocation",
      description: "mcpParamProjectDescription",
      readme: "mcpParamProjectReadme",
    },
    example: () => ({ name: "my-new-app", description: "A small web app." }),
    sampleResult: () => json({ project: "my-new-app", path: "D:/WorkSpace/Projects/my-new-app", next: "Use this path as project with the other tools." }),
  },
  rename_project: {
    group: "projects",
    summary: "mcpToolRenameProject",
    returns: "mcpReturnsRenameProject",
    params: { ...PROJECT, name: "mcpParamNewFolderName" },
    example: ({ project }) => ({ project, name: "my-app-v2" }),
    sampleResult: () => json({ project: "my-app-v2", path: "D:/Projects/my-app-v2", old_path: "D:/Projects/my-app" }),
  },

  get_status: {
    group: "records",
    summary: "mcpToolGetStatus",
    returns: "mcpReturnsGetStatus",
    params: PROJECT,
    example: ({ project }) => ({ project }),
  },
  get_diff: {
    group: "records",
    summary: "mcpToolGetDiff",
    returns: "mcpReturnsGetDiff",
    params: { ...PROJECT, max_bytes: "mcpParamMaxBytes" },
    example: ({ project }) => ({ project, max_bytes: 20000 }),
  },
  save_record: {
    group: "records",
    summary: "mcpToolSaveRecord",
    returns: "mcpReturnsSaveRecord",
    params: {
      ...PROJECT,
      title: "mcpParamTitle",
      description: "mcpParamDescription",
      paths: "mcpParamSavePaths",
      exclude: "mcpParamSaveExclude",
    },
    example: ({ project }, t) => ({ project, title: t("mcpExampleTitle"), description: t("mcpExampleDescription") }),
    sampleResult: (t) => `Saved record 3f2a9c1 "${t("mcpExampleTitle")}" in version main.`,
  },
  list_records: {
    group: "records",
    summary: "mcpToolListRecords",
    returns: "mcpReturnsListRecords",
    params: { ...PROJECT, limit: "mcpParamRecordLimit" },
    example: ({ project }) => ({ project, limit: 5 }),
  },
  restore_record: {
    group: "records",
    summary: "mcpToolRestoreRecord",
    returns: "mcpReturnsRestoreRecord",
    params: { ...PROJECT, record: "mcpParamRecord" },
    example: ({ project }) => ({ project, record: "3f2a9c1" }),
    sampleResult: (t) =>
      `The files are back at record 3f2a9c1 "${t("mcpExampleTitle")}". The unsaved changes were put aside as the version's draft.`,
  },

  list_versions: {
    group: "versions",
    summary: "mcpToolListVersions",
    returns: "mcpReturnsListVersions",
    params: PROJECT,
    example: ({ project }) => ({ project }),
  },
  create_version: {
    group: "versions",
    summary: "mcpToolCreateVersion",
    returns: "mcpReturnsCreateVersion",
    params: { ...PROJECT, name: "mcpParamVersionName", switch: "mcpParamSwitch" },
    example: ({ project }) => ({ project, name: "try-new-layout" }),
    sampleResult: () => "Created version try-new-layout; switch_version switches to it.",
  },
  switch_version: {
    group: "versions",
    summary: "mcpToolSwitchVersion",
    returns: "mcpReturnsSwitchVersion",
    params: { ...PROJECT, version: "mcpParamVersionToSwitch", unsaved: "mcpParamUnsaved" },
    example: ({ project }) => ({ project, version: "try-new-layout", unsaved: "draft" }),
    sampleResult: () => "Switched to version try-new-layout. The unsaved changes were put aside as main's draft.",
  },

  get_ignore_rules: {
    group: "ignore",
    summary: "mcpToolGetIgnoreRules",
    returns: "mcpReturnsGetIgnoreRules",
    params: { ...PROJECT, limit: "mcpParamHiddenLimit" },
    example: ({ project }) => ({ project, limit: 50 }),
  },
  update_ignore_rules: {
    group: "ignore",
    summary: "mcpToolUpdateIgnoreRules",
    returns: "mcpReturnsUpdateIgnoreRules",
    params: { ...PROJECT, add: "mcpParamAdd", remove: "mcpParamRemove" },
    example: ({ project }) => ({ project, add: ["dist/", "*.log"] }),
    sampleResult: () =>
      json({
        added: ["dist/", "*.log"],
        removed: [],
        unchanged: [],
        stopped_saving: ["dist/app.js"],
        next: "Call save_record to record the new rules.",
      }),
  },

  upload_project: {
    group: "sync",
    summary: "mcpToolUploadProject",
    returns: "mcpReturnsUploadProject",
    params: {
      ...PROJECT,
      new_repo: "mcpParamNewRepo",
      private: "mcpParamPrivate",
      description: "mcpParamRepoDescription",
      overwrite: "mcpParamOverwrite",
    },
    example: ({ project }) => ({ project }),
    sampleResult: () => "Uploaded version main.",
  },
  download_project: {
    group: "sync",
    summary: "mcpToolDownloadProject",
    returns: "mcpReturnsDownloadProject",
    params: { ...PROJECT, keep: "mcpParamKeep" },
    example: ({ project }) => ({ project }),
    sampleResult: () => "Downloaded 2 record(s) of version main.",
  },

  list_repos: {
    group: "repos",
    summary: "mcpToolListRepos",
    returns: "mcpReturnsListRepos",
    params: { query: "mcpParamQuery", limit: "mcpParamRepoLimit" },
    example: () => ({ limit: 20 }),
  },
  get_repo_history: {
    group: "repos",
    summary: "mcpToolGetRepoHistory",
    returns: "mcpReturnsGetRepoHistory",
    params: { ...REPO, version: "mcpParamRepoVersion", cursor: "mcpParamCursor" },
    example: ({ repo }) => ({ repo }),
  },
  list_repo_files: {
    group: "repos",
    summary: "mcpToolListRepoFiles",
    returns: "mcpReturnsListRepoFiles",
    params: { ...REPO, version: "mcpParamRepoVersion", path: "mcpParamRepoFolder", recursive: "mcpParamRecursive" },
    example: ({ repo }) => ({ repo }),
  },
  read_repo_file: {
    group: "repos",
    summary: "mcpToolReadRepoFile",
    returns: "mcpReturnsReadRepoFile",
    params: { ...REPO, path: "mcpParamRepoFile", version: "mcpParamRepoVersion" },
    example: ({ repo }) => ({ repo, path: "README.md" }),
  },
  import_repo: {
    group: "repos",
    summary: "mcpToolImportRepo",
    returns: "mcpReturnsImportRepo",
    params: { ...REPO, location: "mcpParamLocation", folder: "mcpParamFolderName" },
    example: ({ repo }) => ({ repo }),
    sampleResult: () =>
      json({ imported: true, project: "my-app", path: "D:/WorkSpace/Projects/my-app", next: "Use the other tools with this path as project." }),
  },
  create_repo: {
    group: "repos",
    summary: "mcpToolCreateRepo",
    returns: "mcpReturnsCreateRepo",
    params: { name: "mcpParamNewRepoName", private: "mcpParamPrivate", description: "mcpParamRepoDescription", readme: "mcpParamReadme" },
    example: () => ({ name: "my-new-app", private: true }),
    sampleResult: () => json({ repo: "me/my-new-app", private: true, address: "https://github.com/me/my-new-app" }),
  },
  rename_repo: {
    group: "repos",
    summary: "mcpToolRenameRepo",
    returns: "mcpReturnsRenameRepo",
    params: { ...REPO, name: "mcpParamNewRepoName" },
    example: ({ repo }) => ({ repo, name: "my-app-v2" }),
    sampleResult: () =>
      json({ repo: "me/my-app-v2", address: "https://github.com/me/my-app-v2", local_projects_relinked: ["D:/Projects/my-app"] }),
  },

  get_release_info: {
    group: "release",
    summary: "mcpToolGetReleaseInfo",
    returns: "mcpReturnsGetReleaseInfo",
    params: PROJECT,
    example: ({ project }) => ({ project }),
  },
  publish_release: {
    group: "release",
    summary: "mcpToolPublishRelease",
    returns: "mcpReturnsPublishRelease",
    params: {
      ...PROJECT,
      version: "mcpParamReleaseVersion",
      title: "mcpParamReleaseTitle",
      notes: "mcpParamNotes",
      files: "mcpParamFiles",
      cloud_build: "mcpParamCloudBuild",
      prerelease: "mcpParamPrerelease",
    },
    example: ({ project }) => ({ project, version: "1.2.0", files: [`${project}/dist/my-app-1.2.0-setup.exe`] }),
    sampleResult: () =>
      json({
        published: "v1.2.0",
        url: "https://github.com/me/my-app/releases/tag/v1.2.0",
        uploaded: [{ name: "my-app-1.2.0-setup.exe", size: 8421376 }],
        all_files: ["my-app-1.2.0-setup.exe"],
      }),
  },
  get_release_status: {
    group: "release",
    summary: "mcpToolGetReleaseStatus",
    returns: "mcpReturnsGetReleaseStatus",
    params: { ...PROJECT, version: "mcpParamStatusVersion" },
    example: ({ project }) => ({ project, version: "1.2.0" }),
  },
};

/** Where an example points when there is no project or repository yet. */
export const EXAMPLE_PROJECT = "D:/Projects/my-app";
export const EXAMPLE_REPO = "me/my-app";
