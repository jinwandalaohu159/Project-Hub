import type * as Monaco from "monaco-editor";

type Configuration = Monaco.languages.LanguageConfiguration;

/** Editing rules (comments, brackets) for the languages added here; Monaco's own ones bring theirs. */
function editingRules(comments: Configuration["comments"]): Configuration {
  const pairs = [
    { open: "{", close: "}" },
    { open: "[", close: "]" },
    { open: "(", close: ")" },
    { open: '"', close: '"' },
    { open: "'", close: "'" },
  ];
  return {
    comments,
    brackets: [["{", "}"], ["[", "]"], ["(", ")"]],
    autoClosingPairs: pairs.map((pair) => (pair.open === pair.close ? { ...pair, notIn: ["string", "comment"] } : pair)),
    surroundingPairs: pairs,
  };
}

const C_STYLE = editingRules({ lineComment: "//", blockComment: ["/*", "*/"] });
const HASH_STYLE = editingRules({ lineComment: "#" });
const MARKUP_STYLE = editingRules({ blockComment: ["<!--", "-->"] });

interface ExtraLanguage {
  id: string;
  extensions?: string[];
  /** Lowercase file names. */
  filenames?: string[];
  rules: Configuration;
}

/**
 * Files Monaco has no language for, or files it lumps in with another language whose grammar
 * would color them wrongly (.tsx and .jsx with plain TypeScript and JavaScript). Their grammars
 * are in grammars.ts under the same ids.
 */
const EXTRA_LANGUAGES: ExtraLanguage[] = [
  { id: "typescriptreact", extensions: [".tsx"], rules: C_STYLE },
  { id: "javascriptreact", extensions: [".jsx"], rules: C_STYLE },
  { id: "vue", extensions: [".vue"], rules: MARKUP_STYLE },
  { id: "svelte", extensions: [".svelte"], rules: MARKUP_STYLE },
  { id: "astro", extensions: [".astro"], rules: MARKUP_STYLE },
  { id: "toml", extensions: [".toml"], filenames: ["cargo.lock", "poetry.lock", "uv.lock"], rules: HASH_STYLE },
  { id: "makefile", extensions: [".mk"], filenames: ["makefile", "gnumakefile"], rules: HASH_STYLE },
  { id: "cmake", extensions: [".cmake"], filenames: ["cmakelists.txt"], rules: HASH_STYLE },
  { id: "nginx", filenames: ["nginx.conf"], rules: HASH_STYLE },
  { id: "dotenv", extensions: [".env"], rules: HASH_STYLE },
  { id: "zig", extensions: [".zig"], rules: C_STYLE },
  { id: "nix", extensions: [".nix"], rules: HASH_STYLE },
  { id: "prisma", extensions: [".prisma"], rules: C_STYLE },
];

/**
 * Which language a file is, from its name: every language Monaco knows (its own list of
 * extensions and file names) plus the ones added here.
 */
export class LanguageCatalog {
  private readonly byExtension = new Map<string, string>();
  private readonly byFilename = new Map<string, string>();

  constructor(monaco: typeof Monaco) {
    for (const language of monaco.languages.getLanguages()) {
      for (const extension of language.extensions ?? []) this.remember(this.byExtension, extension, language.id);
      for (const filename of language.filenames ?? []) this.remember(this.byFilename, filename, language.id);
    }
    const known = new Set(monaco.languages.getLanguages().map((language) => language.id));
    for (const extra of EXTRA_LANGUAGES) {
      if (!known.has(extra.id)) {
        monaco.languages.register({ id: extra.id, extensions: extra.extensions, filenames: extra.filenames });
        monaco.languages.setLanguageConfiguration(extra.id, extra.rules);
      }
      // These take precedence over what Monaco would pick for the same files.
      for (const extension of extra.extensions ?? []) this.byExtension.set(extension, extra.id);
      for (const filename of extra.filenames ?? []) this.byFilename.set(filename, extra.id);
    }
  }

  /** The Monaco language of the file at `path` (any separators); "plaintext" when none fits. */
  resolve(path: string): string {
    const name = path.split(/[\\/]/).pop()?.toLowerCase() ?? "";
    // ".env.local" and the like are dotenv files whatever follows.
    const dotenv = name === ".env" || name.startsWith(".env.") ? "dotenv" : undefined;
    return this.byFilename.get(name) ?? dotenv ?? this.byExtensionOf(name) ?? "plaintext";
  }

  /** "a.d.ts" tries ".d.ts", then ".ts": the longest extension Monaco knows wins. */
  private byExtensionOf(name: string): string | undefined {
    for (let dot = name.indexOf("."); dot !== -1; dot = name.indexOf(".", dot + 1)) {
      const id = this.byExtension.get(name.slice(dot));
      if (id) return id;
    }
    return undefined;
  }

  private remember(map: Map<string, string>, key: string, id: string) {
    const normalized = key.toLowerCase();
    if (!map.has(normalized)) map.set(normalized, id);
  }
}
