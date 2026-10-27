import { describe, it, expect } from "vitest";
import { isRename, noteRename, rekeyRepo } from "../utils/cloudRenames";
import { commitUrl, fileUrl, repoUrl } from "../utils/githubUrls";
import { createSharedRequests } from "../utils/sharedRequest";
import { joinNativePath } from "../utils/path";
import type { CloudRepo } from "../types";

const repo: CloudRepo = {
  id: "R_1",
  full_name: "me/site",
  owner: "me",
  name: "site",
  description: null,
  private: false,
  fork: false,
  archived: false,
  pushed_at: null,
  html_url: "https://github.com/me/site",
  default_branch: "main",
};

describe("GitHub pages for the cloud view", () => {
  it("points at the repository, a version, a file and a record", () => {
    expect(repoUrl(repo, null)).toBe("https://github.com/me/site");
    expect(repoUrl(repo, "feature/x")).toBe("https://github.com/me/site/tree/feature%2Fx");
    expect(fileUrl(repo, "main", "docs/read me.md")).toBe("https://github.com/me/site/blob/main/docs/read%20me.md");
    expect(commitUrl(repo, "abc123")).toBe("https://github.com/me/site/commit/abc123");
  });
});

describe("paths shown for an import", () => {
  it("joins with the separator the folder already uses", () => {
    expect(joinNativePath("D:\\WorkSpace\\Projects", "site")).toBe("D:\\WorkSpace\\Projects\\site");
    expect(joinNativePath("D:\\", "site")).toBe("D:\\site");
    expect(joinNativePath("/home/me/WorkSpace/Projects/", "site")).toBe("/home/me/WorkSpace/Projects/site");
  });
});

describe("shared requests", () => {
  it("lets callers asking for the same thing at once wait on one request", async () => {
    const once = createSharedRequests();
    let calls = 0;
    const task = async () => {
      calls++;
    };
    await Promise.all([once("a", task), once("a", task), once("b", task)]);
    expect(calls).toBe(2);
    await once("a", task);
    expect(calls).toBe(3);
  });
});

describe("renamed repositories", () => {
  it("keep what was read of them under the new name", () => {
    const cache = new Map<string, number>([
      ["me/site", 1],
      ["me/site\nmain", 2],
      ["me/site@abc", 3],
      ["me/site-old", 4],
    ]);
    rekeyRepo(cache, "me/site", "me/web");
    expect([...cache.keys()].sort()).toEqual(["me/site-old", "me/web", "me/web\nmain", "me/web@abc"]);
    noteRename("me/site", "me/web");
    expect(isRename("me/site", "me/web")).toBe(true);
    expect(isRename("me/site", "me/other")).toBe(false);
  });
});
