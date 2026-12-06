import type * as Monaco from "monaco-editor";
import type { EditorTheme, TokenRole } from "./types";
import { EDITOR_THEMES } from "./palettes";

/** Turning palettes into Monaco themes: which tokens each kind of code colors, and derived colors. */

const TOKEN_SCOPES: Record<TokenRole, string[]> = {
  comment: ["comment"],
  keyword: ["keyword"],
  string: ["string"],
  escape: ["string.escape"],
  number: ["number"],
  regexp: ["regexp"],
  type: ["type"],
  function: ["function"],
  variable: ["variable"],
  identifier: ["identifier"],
  constant: ["constant"],
  delimiter: ["delimiter"],
  operator: ["operator"],
  tag: ["tag"],
  attributeName: ["attribute.name"],
  attributeValue: ["attribute.value"],
  key: ["key", "string.key.json"],
};

/** The Monaco token a role is colored by; tokenizers that know roles (see utils/highlight) emit it. */
export function monacoTokenFor(role: TokenRole): string {
  return TOKEN_SCOPES[role][0];
}

/** Adds an alpha channel to a #rrggbb color; colors that already have one are kept. */
function withAlpha(color: string, alpha: string) {
  return color.length === 7 ? `${color}${alpha}` : color;
}

/**
 * A role a palette leaves out takes the color of a close one it has, rather than Monaco's own
 * default for it (VS blues, foreign to e.g. the warm themes).
 */
const ROLE_FALLBACKS: Partial<Record<TokenRole, TokenRole>> = {
  escape: "string",
  regexp: "string",
  attributeValue: "string",
  constant: "variable",
  key: "variable",
  attributeName: "variable",
  operator: "delimiter",
  tag: "keyword",
};

/** Each role's color in `palette`, with fallbacks for roles it leaves out. */
function roleColors(palette: EditorTheme["palette"]): [TokenRole, string][] {
  return (Object.keys(TOKEN_SCOPES) as TokenRole[]).flatMap((role) => {
    const fallback = ROLE_FALLBACKS[role];
    const color = palette.tokens[role] ?? (fallback ? palette.tokens[fallback] : undefined);
    return color ? [[role, color] as [TokenRole, string]] : [];
  });
}

export function toMonacoTheme(theme: EditorTheme): Monaco.editor.IStandaloneThemeData {
  const { palette } = theme;
  const rules: Monaco.editor.ITokenThemeRule[] = [];
  for (const [role, color] of roleColors(palette)) {
    const fontStyle = role === "comment" && palette.italicComments ? "italic" : undefined;
    for (const token of TOKEN_SCOPES[role]) {
      rules.push({ token, foreground: color.replace("#", ""), ...(fontStyle ? { fontStyle } : {}) });
    }
  }
  return {
    base: theme.kind === "light" ? "vs" : "vs-dark",
    inherit: true,
    rules,
    colors: {
      "editor.background": palette.background,
      "editor.foreground": palette.foreground,
      "editor.lineHighlightBackground": palette.lineHighlight,
      // No outline around the current line: the highlight alone marks it.
      "editor.lineHighlightBorder": palette.lineHighlight,
      "editor.selectionBackground": palette.selection,
      "editor.inactiveSelectionBackground": withAlpha(palette.selection, "80"),
      "editor.selectionHighlightBackground": withAlpha(palette.selection, "60"),
      "editorCursor.foreground": palette.cursor,
      "editorLineNumber.foreground": palette.lineNumber,
      "editorLineNumber.activeForeground": palette.lineNumberActive,
      "editorGutter.background": palette.background,
      "editorGutter.foldingControlForeground": palette.lineNumber,
      "editorIndentGuide.background": palette.indentGuide,
      "editorIndentGuide.activeBackground": palette.indentGuideActive,
      "editorBracketMatch.background": withAlpha(palette.selection, "80"),
      "editorBracketMatch.border": withAlpha(palette.lineNumber, "80"),
      "editorOverviewRuler.border": palette.indentGuide,
      "scrollbarSlider.background": withAlpha(palette.lineNumber, "30"),
      "scrollbarSlider.hoverBackground": withAlpha(palette.lineNumber, "50"),
      "scrollbarSlider.activeBackground": withAlpha(palette.lineNumber, "70"),
      ...palette.colors,
    },
  };
}

/** Registers every theme with Monaco; switching is then just `monaco.editor.setTheme(id)`. */
export function defineEditorThemes(monaco: typeof Monaco) {
  for (const theme of EDITOR_THEMES) {
    monaco.editor.defineTheme(theme.id, toMonacoTheme(theme));
  }
}
