import { describe, it, expect } from "vitest";
import { folderNameProblem, repoNameProblem } from "../utils/names";

describe("new names", () => {
  it("are folder names every system accepts", () => {
    expect(folderNameProblem("")).toBeNull();
    expect(folderNameProblem(" 我的项目 ")).toBeNull();
    for (const name of ["a/b", "a\\b", "a:b", "a?", ".."]) expect(folderNameProblem(name), name).toBe("NAME_INVALID_CHARS");
  });

  it("are repository names GitHub keeps as they are", () => {
    expect(repoNameProblem("my-app.v2_x")).toBeNull();
    for (const name of ["my app", "我的", "a/b", "."]) expect(repoNameProblem(name), name).toBe("REPO_NAME_INVALID");
  });
});
