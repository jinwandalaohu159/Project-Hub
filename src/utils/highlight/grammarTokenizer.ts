import type * as Monaco from "monaco-editor";
import type { HighlighterCore } from "shiki/core";
import type { IGrammar, StateStack } from "shiki/textmate";
import type { GrammarSource } from "./grammars";
import { ROLE_THEME, roleTokensFor } from "./roles";

/** Longer lines are shown uncolored, as Monaco does: tokenizing them could freeze the view. */
const MAX_LINE_LENGTH = 20_000;
/** A line taking longer than this is colored only as far as the grammar got. */
const LINE_TIME_LIMIT_MS = 500;

type TextMate = typeof import("shiki/textmate");

/** Monaco's tokenizer state: where the grammar stands at the end of a line. */
class GrammarState implements Monaco.languages.IState {
  constructor(readonly stack: StateStack) {}

  clone(): GrammarState {
    // Grammar states are immutable.
    return this;
  }

  equals(other: Monaco.languages.IState): boolean {
    return other instanceof GrammarState && (other.stack === this.stack || other.stack.equals(this.stack));
  }
}

interface Engine {
  highlighter: HighlighterCore;
  textmate: TextMate;
  /** The Monaco token for each color the role theme gives tokens. */
  roleTokens: string[];
}

/**
 * Colors Monaco languages with TextMate grammars (the ones VS Code uses, from Shiki) instead of
 * Monaco's simpler built-in rules, which tell keywords, strings and comments apart but leave
 * functions, types and the like all the same color. Grammars load on first use.
 */
export class GrammarTokenizer {
  private engine: Promise<Engine> | null = null;
  private readonly prepared = new Map<string, Promise<boolean>>();

  constructor(
    private readonly monaco: typeof Monaco,
    /** The grammar of each language it colors, by Monaco language id. */
    private readonly grammars: Readonly<Record<string, GrammarSource>>,
  ) {}

  /**
   * Has `languageId` colored by its grammar from now on; models created afterwards use it. Resolves
   * to false (Monaco's own coloring stays) when it has no grammar or the grammar cannot be loaded.
   */
  prepare(languageId: string): Promise<boolean> {
    const grammar = this.grammars[languageId];
    if (!grammar) return Promise.resolve(false);
    let ready = this.prepared.get(languageId);
    if (!ready) {
      ready = this.register(languageId, grammar).then(
        () => true,
        (error) => {
          console.warn(`No grammar coloring for ${languageId}:`, error);
          return false;
        },
      );
      this.prepared.set(languageId, ready);
    }
    return ready;
  }

  private async register(languageId: string, grammar: GrammarSource) {
    const [engine, { default: registrations }] = await Promise.all([this.load(), grammar.load()]);
    // With the grammars it embeds (e.g. CSS and JavaScript inside HTML).
    await engine.highlighter.loadLanguage(registrations);
    const provider = this.provider(engine, engine.highlighter.getLanguage(grammar.name));
    // Replaces Monaco's own rules, including a load of them that may already be under way.
    this.monaco.languages.registerTokensProviderFactory(languageId, { create: () => provider });
    this.monaco.languages.setTokensProvider(languageId, provider);
  }

  private load(): Promise<Engine> {
    this.engine ??= (async () => {
      const [{ createHighlighterCore }, { createJavaScriptRegexEngine }, textmate] = await Promise.all([
        import("shiki/core"),
        import("shiki/engine/javascript"),
        import("shiki/textmate"),
      ]);
      // The JavaScript engine needs no WebAssembly; patterns it cannot run are skipped, not fatal.
      const highlighter = await createHighlighterCore({
        themes: [ROLE_THEME],
        langs: [],
        engine: createJavaScriptRegexEngine({ forgiving: true }),
      });
      const { colorMap } = highlighter.setTheme(ROLE_THEME.name!);
      return { highlighter, textmate, roleTokens: roleTokensFor(colorMap) };
    })();
    return this.engine;
  }

  private provider({ textmate, roleTokens }: Engine, grammar: IGrammar): Monaco.languages.TokensProvider {
    const plain = (state: Monaco.languages.IState) => ({ tokens: [{ startIndex: 0, scopes: "" }], endState: state });
    return {
      getInitialState: () => new GrammarState(textmate.INITIAL),
      tokenize: (line, state) => {
        if (line.length > MAX_LINE_LENGTH) return plain(state);
        try {
          const result = grammar.tokenizeLine2(line, (state as GrammarState).stack, LINE_TIME_LIMIT_MS);
          const tokens: Monaco.languages.IToken[] = [];
          for (let i = 0; i < result.tokens.length; i += 2) {
            const color = textmate.EncodedTokenMetadata.getForeground(result.tokens[i + 1]);
            tokens.push({ startIndex: result.tokens[i], scopes: roleTokens[color] ?? "" });
          }
          return { tokens, endState: new GrammarState(result.ruleStack) };
        } catch {
          // A grammar failing on one line leaves that line plain rather than breaking the view.
          return plain(state);
        }
      },
    };
  }
}
