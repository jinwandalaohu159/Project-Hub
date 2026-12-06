import type { ThemeRegistration } from "shiki/core";
import type { TokenRole } from "../editorThemes/types";
import { monacoTokenFor } from "../editorThemes/monaco";

/**
 * Which kind of code (a theme's color role) each TextMate scope is, following VS Code's own themes.
 * TextMate picks the most specific match, so "keyword.operator" is an operator while "keyword" is a
 * keyword. Scopes not listed keep the theme's plain text color.
 */
const ROLE_SCOPES: Partial<Record<TokenRole, string[]>> = {
  comment: ["comment", "punctuation.definition.comment", "markup.quote"],
  keyword: [
    "keyword",
    "storage",
    "constant.language",
    "variable.language",
    "keyword.operator.new",
    "keyword.operator.expression",
    "keyword.operator.wordlike",
    "keyword.operator.logical.python",
    "markup.heading",
  ],
  operator: ["keyword.operator"],
  string: ["string", "punctuation.definition.string", "markup.inline.raw", "constant.other.symbol"],
  escape: ["constant.character.escape", "constant.other.placeholder"],
  regexp: ["string.regexp"],
  number: ["constant.numeric", "keyword.other.unit"],
  type: [
    "entity.name.type",
    "entity.name.class",
    "entity.name.namespace",
    "entity.other.inherited-class",
    "support.type",
    "support.class",
  ],
  function: ["entity.name.function", "support.function"],
  variable: ["variable", "meta.definition.variable.name", "support.variable", "entity.name.variable"],
  constant: [
    "variable.other.constant",
    "variable.other.enummember",
    "constant.other",
    "support.constant",
    "entity.name.constant",
  ],
  tag: ["entity.name.tag"],
  attributeName: ["entity.other.attribute-name"],
  key: ["support.type.property-name", "meta.object-literal.key"],
  delimiter: ["punctuation", "meta.brace"],
};

/**
 * A theme only used to tokenize: each role gets a color of its own, so the color a token comes out
 * with says which role it is. Code is tokenized once whatever theme is shown; switching themes only
 * recolors the roles.
 */
const ROLES = Object.keys(ROLE_SCOPES) as TokenRole[];
const roleColor = (index: number) => `#0000${(index + 1).toString(16).padStart(2, "0")}`;

export const ROLE_THEME: ThemeRegistration = {
  name: "project-hub-roles",
  type: "dark",
  fg: "#000000",
  bg: "#ffffff",
  tokenColors: ROLES.map((role, index) => ({
    scope: ROLE_SCOPES[role],
    settings: { foreground: roleColor(index) },
  })),
};

/** For each color of the tokenizer's color map, the Monaco token its role is colored by ("" for plain text). */
export function roleTokensFor(colorMap: readonly string[]): string[] {
  const byColor = new Map(ROLES.map((role, index) => [roleColor(index), monacoTokenFor(role)]));
  return colorMap.map((color) => byColor.get(color?.toLowerCase()) ?? "");
}
