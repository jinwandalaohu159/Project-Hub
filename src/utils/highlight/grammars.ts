import type { LanguageRegistration } from "shiki/core";

/** A TextMate grammar from Shiki: its name there and how to load it (with the grammars it embeds). */
export interface GrammarSource {
  name: string;
  load: () => Promise<{ default: LanguageRegistration[] }>;
}

const grammar = (name: string, load: GrammarSource["load"]): GrammarSource => ({ name, load });

/**
 * The grammar for each language the content panel colors, by Monaco language id (the ids
 * languages.ts adds included). Listed one by one so only these end up in the app; a language
 * without an entry keeps Monaco's own coloring.
 */
export const GRAMMARS: Readonly<Record<string, GrammarSource>> = {
  astro: grammar("astro", () => import("shiki/langs/astro.mjs")),
  bat: grammar("bat", () => import("shiki/langs/bat.mjs")),
  bicep: grammar("bicep", () => import("shiki/langs/bicep.mjs")),
  c: grammar("c", () => import("shiki/langs/c.mjs")),
  clojure: grammar("clojure", () => import("shiki/langs/clojure.mjs")),
  cmake: grammar("cmake", () => import("shiki/langs/cmake.mjs")),
  coffeescript: grammar("coffee", () => import("shiki/langs/coffee.mjs")),
  cpp: grammar("cpp", () => import("shiki/langs/cpp.mjs")),
  csharp: grammar("csharp", () => import("shiki/langs/csharp.mjs")),
  css: grammar("css", () => import("shiki/langs/css.mjs")),
  dart: grammar("dart", () => import("shiki/langs/dart.mjs")),
  dockerfile: grammar("docker", () => import("shiki/langs/docker.mjs")),
  dotenv: grammar("dotenv", () => import("shiki/langs/dotenv.mjs")),
  elixir: grammar("elixir", () => import("shiki/langs/elixir.mjs")),
  fsharp: grammar("fsharp", () => import("shiki/langs/fsharp.mjs")),
  go: grammar("go", () => import("shiki/langs/go.mjs")),
  graphql: grammar("graphql", () => import("shiki/langs/graphql.mjs")),
  handlebars: grammar("handlebars", () => import("shiki/langs/handlebars.mjs")),
  hcl: grammar("hcl", () => import("shiki/langs/hcl.mjs")),
  html: grammar("html", () => import("shiki/langs/html.mjs")),
  ini: grammar("ini", () => import("shiki/langs/ini.mjs")),
  java: grammar("java", () => import("shiki/langs/java.mjs")),
  javascript: grammar("javascript", () => import("shiki/langs/javascript.mjs")),
  javascriptreact: grammar("jsx", () => import("shiki/langs/jsx.mjs")),
  julia: grammar("julia", () => import("shiki/langs/julia.mjs")),
  kotlin: grammar("kotlin", () => import("shiki/langs/kotlin.mjs")),
  less: grammar("less", () => import("shiki/langs/less.mjs")),
  lua: grammar("lua", () => import("shiki/langs/lua.mjs")),
  makefile: grammar("make", () => import("shiki/langs/make.mjs")),
  markdown: grammar("markdown", () => import("shiki/langs/markdown.mjs")),
  mdx: grammar("mdx", () => import("shiki/langs/mdx.mjs")),
  mysql: grammar("sql", () => import("shiki/langs/sql.mjs")),
  nginx: grammar("nginx", () => import("shiki/langs/nginx.mjs")),
  nix: grammar("nix", () => import("shiki/langs/nix.mjs")),
  "objective-c": grammar("objective-c", () => import("shiki/langs/objective-c.mjs")),
  pascal: grammar("pascal", () => import("shiki/langs/pascal.mjs")),
  perl: grammar("perl", () => import("shiki/langs/perl.mjs")),
  pgsql: grammar("sql", () => import("shiki/langs/sql.mjs")),
  php: grammar("php", () => import("shiki/langs/php.mjs")),
  powershell: grammar("powershell", () => import("shiki/langs/powershell.mjs")),
  prisma: grammar("prisma", () => import("shiki/langs/prisma.mjs")),
  proto: grammar("proto", () => import("shiki/langs/proto.mjs")),
  pug: grammar("pug", () => import("shiki/langs/pug.mjs")),
  python: grammar("python", () => import("shiki/langs/python.mjs")),
  r: grammar("r", () => import("shiki/langs/r.mjs")),
  razor: grammar("razor", () => import("shiki/langs/razor.mjs")),
  restructuredtext: grammar("rst", () => import("shiki/langs/rst.mjs")),
  ruby: grammar("ruby", () => import("shiki/langs/ruby.mjs")),
  rust: grammar("rust", () => import("shiki/langs/rust.mjs")),
  scala: grammar("scala", () => import("shiki/langs/scala.mjs")),
  scheme: grammar("scheme", () => import("shiki/langs/scheme.mjs")),
  scss: grammar("scss", () => import("shiki/langs/scss.mjs")),
  shell: grammar("shellscript", () => import("shiki/langs/shellscript.mjs")),
  solidity: grammar("solidity", () => import("shiki/langs/solidity.mjs")),
  sql: grammar("sql", () => import("shiki/langs/sql.mjs")),
  svelte: grammar("svelte", () => import("shiki/langs/svelte.mjs")),
  swift: grammar("swift", () => import("shiki/langs/swift.mjs")),
  systemverilog: grammar("system-verilog", () => import("shiki/langs/system-verilog.mjs")),
  tcl: grammar("tcl", () => import("shiki/langs/tcl.mjs")),
  toml: grammar("toml", () => import("shiki/langs/toml.mjs")),
  twig: grammar("twig", () => import("shiki/langs/twig.mjs")),
  typescript: grammar("typescript", () => import("shiki/langs/typescript.mjs")),
  typescriptreact: grammar("tsx", () => import("shiki/langs/tsx.mjs")),
  vb: grammar("vb", () => import("shiki/langs/vb.mjs")),
  verilog: grammar("verilog", () => import("shiki/langs/verilog.mjs")),
  vue: grammar("vue", () => import("shiki/langs/vue.mjs")),
  wgsl: grammar("wgsl", () => import("shiki/langs/wgsl.mjs")),
  xml: grammar("xml", () => import("shiki/langs/xml.mjs")),
  yaml: grammar("yaml", () => import("shiki/langs/yaml.mjs")),
  zig: grammar("zig", () => import("shiki/langs/zig.mjs")),
};
