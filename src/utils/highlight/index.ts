import type * as Monaco from "monaco-editor";
import { LanguageCatalog } from "./languages";
import { GrammarTokenizer } from "./grammarTokenizer";
import { GRAMMARS } from "./grammars";

/**
 * Code coloring for the content panel: which language a file is (languages.ts), and coloring it
 * with VS Code's TextMate grammars (grammars.ts, grammarTokenizer.ts) in each theme's colors by
 * kind of code (roles.ts).
 */
export class CodeLanguages {
  private readonly catalog: LanguageCatalog;
  private readonly tokenizer: GrammarTokenizer;

  constructor(monaco: typeof Monaco) {
    this.catalog = new LanguageCatalog(monaco);
    this.tokenizer = new GrammarTokenizer(monaco, GRAMMARS);
  }

  /** The Monaco language for the file at `path`, ready to color it; "plaintext" when unknown. */
  async prepare(path: string): Promise<string> {
    const id = this.catalog.resolve(path);
    await this.tokenizer.prepare(id);
    return id;
  }
}
