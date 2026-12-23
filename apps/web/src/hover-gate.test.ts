// @vitest-environment node
// #8772: a tap on a touch screen leaves no hover look behind. Every sheet goes through Vite's `preprocessCSS` with the config
// `vite.config.ts` resolves to, so a config that stops running `hover-gate.ts` fails here too.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { preprocessCSS, resolveConfig, type ResolvedConfig } from "vite";
import { beforeAll, describe, expect, it } from "vitest";

import { files } from "./test/sourceFiles.ts";

const SRC = dirname(fileURLToPath(import.meta.url));
const WEB = join(SRC, "..");

let config: ResolvedConfig;
beforeAll(async () => {
  config = await resolveConfig({ configFile: join(WEB, "vite.config.ts"), root: WEB, logLevel: "silent" }, "serve");
});

const HOVER_MEDIA = "@media (hover: hover)";

/** Each style rule of the built `css`, its selector on one line, and whether a hover media query holds it. */
function rulesOf(css: string): { selector: string; gated: boolean }[] {
  const rules: { selector: string; gated: boolean }[] = [];
  const open: string[] = [];
  let prelude = "";
  // Comments go first and a string is one token, so neither's braces count.
  for (const [token] of css.replace(/\/\*[\s\S]*?\*\//g, " ").matchAll(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[{};]|[^"'{};]+/g)) {
    if (token === "{") {
      const selector = prelude.trim().replace(/\s+/g, " ");
      if (!selector.startsWith("@")) rules.push({ selector, gated: open.some((at) => /^@media\b.*\(\s*hover\s*:\s*hover\s*\)/.test(at)) });
      open.push(selector);
      prelude = "";
    } else if (token === "}") {
      open.pop();
      prelude = "";
    } else if (token === ";") prelude = "";
    else prelude += token;
  }
  return rules;
}

/** A `:hover` that is not inside a `:not()`, whose brackets nest two deep at most in these sheets. */
const positiveHover = (selector: string): boolean => selector.replace(/:not\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)/g, "").includes(":hover");

async function build(css: string, name = "fixture.css"): Promise<string> {
  return (await preprocessCSS(css, join(SRC, name), config)).code;
}
const squash = (css: string): string => css.replace(/\s+/g, " ").replace(/ ?([{}:;,]) ?/g, "$1").trim();

describe("#8772 hover looks are gated to a pointer that can hover", () => {
  it("#8772 a plain hover rule moves into the hover media query, in place", async () => {
    const out = await build(".a { top: 0 } .a:hover { top: 1px } .a[disabled]:hover { top: 0 }");
    expect(squash(out)).toBe(squash(`.a { top: 0 } ${HOVER_MEDIA} { .a:hover { top: 1px } } ${HOVER_MEDIA} { .a[disabled]:hover { top: 0 } }`));
  });

  it("#8772 a mixed selector list keeps its focus and state selectors ungated", async () => {
    const out = await build('.a:hover, .a:focus-visible, .a[data-open="true"] { top: 1px }');
    expect(squash(out)).toBe(squash(`.a:focus-visible, .a[data-open="true"] { top: 1px } ${HOVER_MEDIA} { .a:hover { top: 1px } }`));
  });

  it("#8772 an :is() holding :hover keeps its other arguments ungated", async () => {
    const out = await build(".a:is(:hover, :focus-visible) { top: 1px } .b:where(:not(.c, .d)):hover { top: 2px }");
    expect(squash(out)).toBe(
      squash(`.a:is(:focus-visible) { top: 1px } ${HOVER_MEDIA} { .a:is(:hover, :focus-visible) { top: 1px } } ${HOVER_MEDIA} { .b:where(:not(.c, .d)):hover { top: 2px } }`),
    );
  });

  it("#8772 a rule already gated, and :not(:hover), are left alone", async () => {
    const css = `${HOVER_MEDIA} and (pointer: fine) { .a:hover { top: 1px } } .b:not(:hover):not(:focus-within) .c { top: 2px }`;
    expect(squash(await build(css))).toBe(squash(css));
    // A query that also holds for a finger gates nothing.
    const coarse = "@media (pointer: coarse), (hover: none) { .d:hover { top: 3px } }";
    expect(squash(await build(coarse))).toBe(squash(`@media (pointer: coarse), (hover: none) { ${HOVER_MEDIA} { .d:hover { top: 3px } } }`));
  });

  it("#8772 the card name's rule is left whole", async () => {
    const css = ".cf:hover .card-name.card-name-hover, .card:hover .cf .card-name.card-name-hover, .card:focus-visible .card-name-hover { opacity: 1 }";
    expect(squash(await build(css))).toBe(squash(css));
  });

  it("#8772 every positive :hover in src's stylesheets is gated, but the named exception", async () => {
    let gated = 0;
    const ungated: string[] = [];
    for (const path of files(SRC, ".css")) {
      const sheet = relative(SRC, path).replaceAll("\\", "/");
      for (const rule of rulesOf(await build(readFileSync(path, "utf8"), sheet))) {
        if (!positiveHover(rule.selector)) continue;
        if (rule.gated) gated += 1;
        else if (!rule.selector.includes(".card-name-hover")) ungated.push(`${sheet}: ${rule.selector}`);
      }
    }
    expect(ungated).toEqual([]);
    expect(gated, "the scan found hover rules").toBeGreaterThan(50);
  });

  it("#8772 the dungeon map's open details stay outside the hover query", async () => {
    const sheet = "dungeon/map/run.css";
    const rules = rulesOf(await build(readFileSync(join(SRC, sheet), "utf8"), sheet));
    const open = rules.filter((rule) => rule.selector.includes('[data-open="true"] .dungeon-run-map__tip'));
    expect(open.map((rule) => rule.gated)).toEqual([false]);
    expect(rules.filter((rule) => rule.selector.includes(":hover .dungeon-run-map__tip")).map((rule) => rule.gated)).toEqual([true]);
  });

  it("#8772 the stats page's :focus twins of a hover look rest on a touch screen", async () => {
    const sheet = "routes/stats.css";
    const out = squash(await build(readFileSync(join(SRC, sheet), "utf8"), sheet));
    const touch = out.slice(out.indexOf("@media (hover:none){"));
    const twins: [control: string, reset: string][] = [
      [".stats-grid-card", "transform:none"],
      [".stats-th--sortable", "background:var(--bg-sunken)"],
      [".stats-tr", "outline-color:transparent"],
    ];
    for (const [control, reset] of twins) {
      expect(touch).toMatch(new RegExp(`\\${control}:focus:not\\(:focus-visible\\)\\{[^}]*${reset.replace(/[()]/g, "\\$&")}`));
    }
  });
});
