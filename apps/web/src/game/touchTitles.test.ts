// Holds every hover `title=` in the client's code to a registered touch path (#7106 for the board and the card faces,
// #7501 for every other screen: the replay toolbar, Duos, the menus, the collection, stats, assault and the rest).
// A `title` is words a finger never reads, and the same miss shipped three times, each found by a survey and fixed
// in its own patch: the modifier badges (#2321), the +n keyword fold (#6943) and the title-only badges (#6988). So the
// suite names each tooltip once, in touchTitles.registry.ts, with the way a touch player reads the same words.
//
// Upkeep: a new `title=` on a lowercase element anywhere under `src/` fails this test until it gets one line in
// TITLES (the failure prints it, ready to fill in). The paths and the rest of the table's rules are in the registry's
// header. A `title=` on a `BadgeBubble` needs no line, only its `note`, since the bubble is what the element is. A
// `title=` on another capitalised tag is that component's prop, listed in COMPONENT_TITLES with where it goes; one
// that forwards it to its own hover title (`forwards: true`) has each call site held to TITLES like a lowercase element.
// A line that matches no site, or at the wrong count, also fails, so the table cannot decay into a list nobody reads.
//
// The sources are parsed once per run with the TypeScript compiler, as writing.test.ts does, and a file that holds
// no `title` is never parsed.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";
import { beforeAll, describe, expect, it } from "vitest";

import { COMPONENT_TITLES, TITLES, type TitleEntry, type TouchPath } from "./touchTitles.registry.ts";

const SRC = dirname(dirname(fileURLToPath(import.meta.url)));
// Every source root: `src/` whole, so a screen added tomorrow is held to the registry without a line here. Files
// under a `test/` folder and `*.test.tsx` are skipped (`sources`).
const ROOTS = ["."];
const PATHS: readonly TouchPath[] = ["bubble", "press", "printed", "sheet", "desktop-only"];

type Site = {
  /** Relative to `src/`, with forward slashes. */
  file: string;
  line: number;
  tag: string;
  expr: string;
  className: string | undefined;
};

type Parsed = { sites: Site[]; bubbles: Set<string>; bubbleNoNote: Site[] };

/** `title`'s expression with its whitespace collapsed, so the registry's key survives a reformat. */
function normalise(text: string): string {
  return text
    .replace(/\s+/g, " ")
    .replace(/([({[]) /g, "$1")
    .replace(/,? ([)}\]])/g, "$1");
}

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" ? [] : sources(path);
    return name.endsWith(".tsx") && !/\.test\.tsx$/.test(name) ? [path] : [];
  });
}

/** The literal a `className` attribute holds, when it holds one. */
function literalClass(attributes: ts.JsxAttributes, file: ts.SourceFile): string | undefined {
  for (const attribute of attributes.properties) {
    if (!ts.isJsxAttribute(attribute) || attribute.name.getText(file) !== "className") continue;
    const init = attribute.initializer;
    if (init === undefined) return undefined;
    if (ts.isStringLiteral(init)) return init.text;
    if (ts.isJsxExpression(init) && init.expression !== undefined && ts.isStringLiteralLike(init.expression)) return init.expression.text;
  }
  return undefined;
}

let cached: Parsed | undefined;

/** Every source parsed once: the `title=` sites, and the files holding a bubble. */
function parsed(): Parsed {
  if (cached !== undefined) return cached;
  const sites: Site[] = [];
  const bubbles = new Set<string>();
  const bubbleNoNote: Site[] = [];
  for (const root of ROOTS) {
    for (const path of sources(join(SRC, root))) {
      const text = readFileSync(path, "utf8");
      if (!/\btitle\s*=/.test(text)) continue;
      const name = relative(SRC, path).split("\\").join("/");
      // No doc comments and no parent pointers, as writing.test.ts parses: the walk goes down only.
      const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
      const file = ts.createSourceFile(path, text, options, false, ts.ScriptKind.TSX);
      const visit = (node: ts.Node): void => {
        if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) return;
        if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
          const tag = node.tagName.getText(file);
          if (tag === "BadgeBubble") bubbles.add(name);
          const attributes = node.attributes.properties.filter((attribute): attribute is ts.JsxAttribute => ts.isJsxAttribute(attribute));
          const title = attributes.find((attribute) => attribute.name.getText(file) === "title");
          if (title !== undefined) {
            const init = title.initializer;
            const expression = init !== undefined && ts.isJsxExpression(init) ? init.expression : init;
            const site: Site = {
              file: name,
              line: file.getLineAndCharacterOfPosition(title.getStart(file)).line + 1,
              tag,
              expr: expression === undefined ? "" : normalise(expression.getText(file)),
              className: literalClass(node.attributes, file),
            };
            sites.push(site);
            if (tag === "BadgeBubble" && !attributes.some((attribute) => attribute.name.getText(file) === "note")) bubbleNoNote.push(site);
          }
        } else if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && (node.expression.text === "useBubble" || node.expression.text === "bubblePlacement")) {
          bubbles.add(name);
        }
        ts.forEachChild(node, visit);
      };
      visit(file);
    }
  }
  cached = { sites, bubbles, bubbleNoNote };
  return cached;
}

const at = (site: Site): string => `${site.file}:${String(site.line)}`;

/** The registry line a missing site needs, to paste and fill in. */
function suggestion(site: Site): string {
  const extra = site.className === undefined ? "" : `, className: ${JSON.stringify(site.className)}`;
  return `{ file: ${JSON.stringify(site.file)}, expr: ${JSON.stringify(site.expr)}${extra}, path: "…", why: "…" },`;
}

const keyOf = (file: string, expr: string, className: string | undefined): string => `${file}\0${expr}\0${className ?? ""}`;

const BY_KEY = new Map<string, TitleEntry>(TITLES.map((entry) => [keyOf(entry.file, entry.expr, entry.className), entry]));

/** The entry holding `site`: one naming its class first, else the one naming none. */
function entryFor(site: Site): TitleEntry | undefined {
  return BY_KEY.get(keyOf(site.file, site.expr, site.className)) ?? BY_KEY.get(keyOf(site.file, site.expr, undefined));
}

/** The tags whose `title` prop lands on a hover title of their own element, so their call sites are tooltips. */
const FORWARDING = new Set(COMPONENT_TITLES.filter((entry) => entry.forwards === true).map((entry) => entry.tag));

/** The tooltips the registry holds: the lowercase elements' `title=` and a forwarding component's call sites. */
function hoverSites(): Site[] {
  return parsed().sites.filter((site) => !/^[A-Z]/.test(site.tag) || FORWARDING.has(site.tag));
}

describe("touch paths for the hover titles of the client", () => {
  // The one pass over the sources is setup, not an assertion: it runs here, once.
  beforeAll(() => {
    parsed();
  });

  it("finds the titles it holds the registry to", () => {
    expect(hoverSites().length).toBeGreaterThan(60);
    expect(parsed().sites.some((site) => site.tag === "BadgeBubble")).toBe(true);
  });

  it("every title= has a registry entry", () => {
    const lonely = hoverSites().filter((site) => entryFor(site) === undefined);
    expect(
      lonely.map((site) => `${at(site)}: title={${site.expr}} has no touch path; add to TITLES in touchTitles.registry.ts: ${suggestion(site)}`),
    ).toEqual([]);
  });

  it("scans every root, the replay toolbar and the screens outside game/ and cards/ among them", () => {
    const roots = new Set(parsed().sites.map((site) => site.file.split("/")[0]));
    // A root that renders a hover title today; the scan reads all of src/, so each must turn up.
    for (const root of ["replay", "duos", "routes", "collection", "stats", "assault", "practice", "lobby", "together", "inbox", "rank", "emotes", "audio", "shell", "tabs"]) {
      expect(roots.has(root), `${root}/ holds a title= the scan found`).toBe(true);
    }
    expect(hoverSites().some((site) => site.file === "replay/ReplayToolbar.tsx" && site.expr.includes("Back a turn"))).toBe(true);
  });

  it("every BadgeBubble title= comes with the note its bubble shows", () => {
    expect(parsed().bubbleNoNote.map((site) => `${at(site)}: BadgeBubble title={${site.expr}} has no note=`)).toEqual([]);
  });

  it("every component title= is listed with where its words go", () => {
    const listed = new Set(COMPONENT_TITLES.map((entry) => entry.tag));
    const unlisted = parsed()
      .sites.filter((site) => /^[A-Z]/.test(site.tag) && site.tag !== "BadgeBubble" && !listed.has(site.tag))
      .map((site) => `${at(site)}: <${site.tag} title=…> is a component's prop; add it to COMPONENT_TITLES with where its words go`);
    expect(unlisted).toEqual([]);
    const used = new Set(parsed().sites.map((site) => site.tag));
    const stale = COMPONENT_TITLES.filter((entry) => !used.has(entry.tag)).map((entry) => `COMPONENT_TITLES: <${entry.tag}> carries no title= any more`);
    expect(stale).toEqual([]);
    expect(COMPONENT_TITLES.filter((entry) => entry.where.trim() === "")).toEqual([]);
  });

  it("every registry entry still matches a title= site, at its count", () => {
    const counts = new Map<TitleEntry, number>();
    for (const site of hoverSites()) {
      const entry = entryFor(site);
      if (entry !== undefined) counts.set(entry, (counts.get(entry) ?? 0) + 1);
    }
    const wrong = TITLES.flatMap((entry) => {
      const found = counts.get(entry) ?? 0;
      const wanted = entry.count ?? 1;
      return found === wanted ? [] : [`${entry.file}: title={${entry.expr}} is registered ${String(wanted)} time(s) and found ${String(found)}`];
    });
    expect(wrong).toEqual([]);
    const keys = TITLES.map((entry) => keyOf(entry.file, entry.expr, entry.className));
    expect(keys.filter((key, index) => keys.indexOf(key) !== index).map((key) => key.split("\0").slice(0, 2).join(" "))).toEqual([]);
  });

  it("every entry names its touch path and a reason", () => {
    const bad = TITLES.flatMap((entry) => {
      const problems: string[] = [];
      if (!PATHS.includes(entry.path)) problems.push(`path ${String(entry.path)} is none of ${PATHS.join(", ")}`);
      if (entry.why.trim() === "") problems.push("no why");
      if (entry.count !== undefined && (!Number.isInteger(entry.count) || entry.count < 2)) problems.push("count is a whole number above 1, or left out");
      return problems.map((problem) => `${entry.file}: title={${entry.expr}}: ${problem}`);
    });
    expect(bad).toEqual([]);
  });

  it("a bubble entry sits in a file that opens a bubble", () => {
    const loose = TITLES.filter((entry) => entry.path === "bubble" && !parsed().bubbles.has(entry.file)).map(
      (entry) => `${entry.file}: title={${entry.expr}} is a bubble, but the file has no BadgeBubble, useBubble or bubblePlacement`,
    );
    expect(loose).toEqual([]);
  });
});
