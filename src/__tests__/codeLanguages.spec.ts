import { describe, it, expect } from "vitest";
import * as monaco from "monaco-editor";
import { CodeLanguages } from "../utils/highlight";

const languages = new CodeLanguages(monaco);

describe("code languages", () => {
  // Guards: mainstream files opening as uncolored plain text (Go and Java once did).
  it("recognizes mainstream files by extension and by name", async () => {
    const cases: Record<string, string> = {
      "D:\\code\\main.go": "go",
      "src/Main.java": "java",
      "lib.rs": "rust",
      "Program.cs": "csharp",
      "build.gradle.kts": "kotlin",
      "types.d.ts": "typescript",
      "App.tsx": "typescriptreact",
      "App.vue": "vue",
      "Dockerfile": "dockerfile",
      "Cargo.lock": "toml",
      ".env.local": "dotenv",
      "notes.unknownext": "plaintext",
    };
    for (const [path, id] of Object.entries(cases)) expect(await languages.prepare(path), path).toBe(id);
  });

  // Guards: Monaco's coarser built-in rules winning over the grammar, which leaves functions, types
  // and macros all one color.
  it("colors code by its grammar, function and type names included", async () => {
    const id = await languages.prepare("lib.rs");
    const model = monaco.editor.createModel("pub struct Repo;\nfn build() { println!(\"x\"); }", id);
    const lines = monaco.editor.tokenize(model.getValue(), id);
    const kinds = (line: number) => lines[line].map((token) => token.type);
    model.dispose();

    expect(kinds(0)).toEqual(expect.arrayContaining(["keyword", "type"]));
    expect(kinds(1)).toEqual(expect.arrayContaining(["keyword", "function", "string"]));
  });
});
