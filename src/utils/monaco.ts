import type * as Monaco from "monaco-editor";
import type { CodeLanguages } from "./highlight";

/** Monaco is large: it is loaded on first use, once. */
let monacoPromise: Promise<typeof Monaco> | null = null;
let languagesPromise: Promise<CodeLanguages> | null = null;

export function loadMonaco(): Promise<typeof Monaco> {
  monacoPromise ??= import("monaco-editor");
  return monacoPromise;
}

/**
 * The Monaco language for a file, by its name, with its coloring ready: create the model only
 * after this resolves. "plaintext" when the language is unknown.
 */
export async function languageForPath(path: string): Promise<string> {
  languagesPromise ??= (async () => {
    const [monaco, { CodeLanguages }] = await Promise.all([loadMonaco(), import("./highlight")]);
    return new CodeLanguages(monaco);
  })();
  try {
    return await (await languagesPromise).prepare(path);
  } catch {
    // Without the grammar list (a failed chunk load), files still open, uncolored.
    languagesPromise = null;
    return "plaintext";
  }
}
