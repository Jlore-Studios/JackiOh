// #3633: no stylesheet follows a `:has()` with a universal compound. `.app-shell--wide:has(> .game) > *`
// and `> :not(.game)` (board.css, the game screen) made Blink invalidate the whole shell, the board
// and its effects included, whenever anything under it changed: each read the effects director made
// next forced a restyle of every element on the page, about 110 ms a time under 4x CPU throttling,
// and the living game's phone budget (R3351000) broke by hundreds of milliseconds a frame. A compound
// with a class, an id, an attribute or a type keeps Blink's invalidation to the elements it names.
// jsdom matches no selector the way Blink invalidates it, so this reads every stylesheet as text.
//
// #9421: nor does a mark on `.game` end in a universal compound. `.game[data-hit-stop="true"]
// .fx-layer *` made Chromium restyle everything under the game root each time the mark changed.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

/** apps/web/src, every stylesheet the client ships. */
const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

function cssFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return cssFiles(path);
    return name.endsWith(".css") ? [path] : [];
  });
}

/** Splits `text` at `at` (a character test) outside brackets and quotes, so `:is(a, b)` and `[x="a b"]` stay whole. */
function splitTop(text: string, at: (ch: string) => boolean): string[] {
  const parts: string[] = [];
  let depth = 0;
  let quote: string | null = null;
  let part = "";
  for (const ch of text) {
    if (quote !== null) {
      if (ch === quote) quote = null;
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "[") depth += 1;
    else if (ch === ")" || ch === "]") depth -= 1;
    else if (depth === 0 && at(ch)) {
      parts.push(part);
      part = "";
      continue;
    }
    part += ch;
  }
  parts.push(part);
  return parts.map((p) => p.trim()).filter((p) => p !== "");
}

/**
 * Every style rule's prelude in `css` (#4009: `/([^{};]+)\{/g` rescans a run from every position).
 */
function preludesOf(css: string): string[] {
  const out: string[] = [];
  let pos = 0;
  for (;;) {
    const open = css.indexOf("{", pos);
    if (open === -1) return out;
    let start = open;
    while (start > pos && css.charAt(start - 1) !== "{" && css.charAt(start - 1) !== "}" && css.charAt(start - 1) !== ";") start--;
    if (start < open) out.push(css.slice(start, open));
    pos = open + 1;
  }
}

/**
 * `selector` with its combinators spaced (`a>b` to `a > b`), as the `\s*([>+~])\s*` to `" $1 "`
 * rewrite does (#4009: the pattern rescans whitespace runs from every position).
 */
function spaceCombinators(selector: string): string {
  let out = "";
  let i = 0;
  let spaced = false;
  while (i < selector.length) {
    const char = selector.charAt(i);
    if (char === ">" || char === "+" || char === "~") {
      if (!spaced) {
        let end = out.length;
        while (end > 0 && /\s/.test(out.charAt(end - 1))) end--;
        out = out.slice(0, end);
      }
      out += ` ${char} `;
      spaced = true;
      i++;
      while (i < selector.length && /\s/.test(selector.charAt(i))) i++;
    } else {
      out += char;
      spaced = false;
      i++;
    }
  }
  return out;
}

/** Every selector in a sheet: each style rule's prelude, nested ones included, split at its commas. */
function selectorsOf(css: string): string[] {
  const code = css.replace(/\/\*[\s\S]*?\*\//g, " ");
  return preludesOf(code)
    .map((prelude) => prelude.trim())
    .filter((prelude) => !prelude.startsWith("@") && !/^(from|to|\d[\d.]*%)(\s*,\s*(from|to|\d[\d.]*%))*$/.test(prelude))
    .flatMap((prelude) => splitTop(prelude, (ch) => ch === ","));
}

/** A selector's compounds, its combinators (` `, `>`, `+`, `~`) dropped. */
function compoundsOf(selector: string): string[] {
  return splitTop(spaceCombinators(selector), (ch) => /\s/.test(ch)).filter((part) => !/^[>+~]$/.test(part));
}

/** A compound's functional pseudo-classes (`:is(…)`, `:not(…)`), each with its argument, and the rest of it. */
function functionalsOf(compound: string): { rest: string; calls: { name: string; arg: string }[] } {
  const calls: { name: string; arg: string }[] = [];
  let rest = "";
  let at = 0;
  for (let open = compound.indexOf("(", at); open !== -1; open = compound.indexOf("(", at)) {
    const head = /:([a-z-]+)$/i.exec(compound.slice(at, open));
    let depth = 0;
    let close = open;
    for (; close < compound.length; close += 1) {
      if (compound[close] === "(") depth += 1;
      if (compound[close] === ")") depth -= 1;
      if (depth === 0) break;
    }
    rest += compound.slice(at, head === null ? open : open - (head[0]?.length ?? 0));
    if (head !== null) calls.push({ name: (head[1] ?? "").toLowerCase(), arg: compound.slice(open + 1, close) });
    at = close + 1;
  }
  return { rest: rest + compound.slice(at), calls };
}

/**
 * A compound that names no class, id, attribute or type an element must have: `*`, `::before`, or
 * only `:not(.x)`, which every other element matches. `:is()` and `:where()` name what each of their
 * arguments names, so `:is(.a, .b)` names its classes and `:is(.a, *)` names nothing.
 */
function universal(compound: string): boolean {
  const { rest, calls } = functionalsOf(compound);
  if (/[.#[]/.test(rest) || /^[a-z]/i.test(rest)) return false;
  return !calls.some(
    ({ name, arg }) =>
      (name === "is" || name === "where") &&
      splitTop(arg, (ch) => ch === ",").every((selector) => {
        const compounds = compoundsOf(selector);
        const last = compounds[compounds.length - 1];
        return last !== undefined && !universal(last);
      }),
  );
}

/** Selectors where a compound holding `:has(` is followed by a combinator and a universal last compound. */
function offenders(css: string): string[] {
  return selectorsOf(css).filter((selector) => {
    const compounds = compoundsOf(selector);
    const last = compounds[compounds.length - 1];
    return last !== undefined && universal(last) && compounds.slice(0, -1).some((compound) => compound.includes(":has("));
  });
}

/**
 * Selectors where a compound on the game root (`.game`) holds `:has(` and a combinator follows it. The
 * root's marks (Game.tsx, FxLayer.tsx, Prompt.tsx) stand for such a `:has()`, which made every change
 * anywhere on the board restyle the elements after it, the board's every testid among them.
 */
function gameAnchored(css: string): string[] {
  return selectorsOf(css).filter((selector) => compoundsOf(selector).slice(0, -1).some((compound) => /\.game(?![\w-])/.test(compound) && compound.includes(":has(")));
}

/**
 * Selectors where a mark on the game root (an attribute on a `.game` compound, one inside `:not()`
 * included) has a combinator after it and the last compound is universal (#9421). A `.game` named only
 * inside a later functional pseudo-class (`:not(…, .game[x] .y)`) is not where the selector starts.
 */
function markAnchored(css: string): string[] {
  return selectorsOf(css).filter((selector) => {
    const compounds = compoundsOf(selector);
    const last = compounds[compounds.length - 1];
    return (
      last !== undefined &&
      universal(last) &&
      compounds.slice(0, -1).some((compound) => /\.game(?![\w-])/.test(functionalsOf(compound).rest) && compound.includes("["))
    );
  });
}

describe("#3633 the stylesheets' :has() selectors", () => {
  it("#3633 the reader flags a :has() followed by a universal compound and nothing else", () => {
    const sheet = `
      /* .x:has(> .y) > * in a comment is not code */
      .shell:has(> .game) > * { margin: 0; }
      .shell:has(> .game) > :not(.game) { margin: 0; }
      .shell:has(> .game) ::before { content: ""; }
      @media (max-width: 600px) { .shell:has(> .game) > * { margin: 0; } }
      .shell:has(> .game) > .bar, .shell:has(> .game) > div { margin: 0; }
      .shell:has(> .game) > [data-x] { margin: 0; }
      .shell:has(> .game) :is(.a, .b), .shell:has(> .game) > :where(.a):not(.b) { margin: 0; }
      .shell:has(> .game) > :is(.a, *) { margin: 0; }
      :has(> .cf[data-depth]) { perspective: 1px; }
      .board > * { margin: 0; }
      @keyframes spin { from { rotate: 0deg; } 50% { rotate: 1deg; } to { rotate: 2deg; } }
    `;
    expect(offenders(sheet)).toEqual([
      ".shell:has(> .game) > *",
      ".shell:has(> .game) > :not(.game)",
      ".shell:has(> .game) ::before",
      ".shell:has(> .game) > *",
      ".shell:has(> .game) > :is(.a, *)",
    ]);
  });

  it("#3633 no :has() selector is followed by a universal compound", () => {
    const found = cssFiles(SRC).flatMap((path) => offenders(readFileSync(path, "utf8")).map((selector) => `${relative(SRC, path)}: ${selector}`));
    expect(found).toEqual([]);
  });

  it("#3633 the reader flags a :has() on the game root with a combinator after it, and nothing else", () => {
    const sheet = `
      .game:has(> .fx-layer[data-fx="on"]) .zone { content: none; }
      .table > .game:has(> .result) .notices:has(> .x) { display: none; }
      .game:has([data-prompt-kind="cell"]) > .zone::after { content: ""; }
      .game[data-fx-layer="on"] .zone, .game:has(> .x), .games:has(> .x) .y, .board .zone:has(> .card) > .lock { margin: 0; }
    `;
    expect(gameAnchored(sheet)).toEqual([
      '.game:has(> .fx-layer[data-fx="on"]) .zone',
      ".table > .game:has(> .result) .notices:has(> .x)",
      '.game:has([data-prompt-kind="cell"]) > .zone::after',
    ]);
  });

  it("#3633 no :has() on the game root has a combinator after it", () => {
    const found = cssFiles(SRC).flatMap((path) => gameAnchored(readFileSync(path, "utf8")).map((selector) => `${relative(SRC, path)}: ${selector}`));
    expect(found).toEqual([]);
  });
});

describe("#9421 the stylesheets' marks on the game root", () => {
  it("#9421 the reader flags a mark on the game root followed by a universal compound, and nothing else", () => {
    const sheet = `
      .game[data-hit-stop="true"] .fx-layer * { animation-play-state: paused; }
      .table > .game[data-x] > * { margin: 0; }
      .game[data-x] .zone ::before { content: ""; }
      .game:not([data-reduced-motion="true"]) > :not(.zone) { margin: 0; }
      @media (max-width: 600px) { .game[data-x] * { margin: 0; } }
      .game[data-x] .zone, .game[data-x]::after, .game .zone > *, .games[data-x] * { margin: 0; }
      .app-shell--wide[data-game-host] > *, :root[data-dragging] * { margin: 0; }
      .fx-layer[data-paused][data-paused="true"] * { animation-play-state: paused; }
      .board .rail:not(.game[data-replay="true"] .rail) > :not(.x) { margin: 0; }
    `;
    expect(markAnchored(sheet)).toEqual([
      '.game[data-hit-stop="true"] .fx-layer *',
      ".table > .game[data-x] > *",
      ".game[data-x] .zone ::before",
      '.game:not([data-reduced-motion="true"]) > :not(.zone)',
      ".game[data-x] *",
    ]);
  });

  it("#9421 no mark on the game root is followed by a universal compound", () => {
    const found = cssFiles(SRC).flatMap((path) => markAnchored(readFileSync(path, "utf8")).map((selector) => `${relative(SRC, path)}: ${selector}`));
    expect(found).toEqual([]);
  });

  it("#9421 the hit-stop pauses the effects layer by its own mark, at the weight it had", () => {
    const css = readFileSync(join(SRC, "game", "board.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");
    const pausing = [...css.matchAll(/\{[^{}]*animation-play-state:\s*paused[^{}]*\}/g)].flatMap((block) => {
      const before = css.slice(0, block.index);
      return selectorsOf(`${before.slice(Math.max(before.lastIndexOf("}"), before.lastIndexOf("{")) + 1)}{}`);
    });
    expect(pausing).toContain('.fx-layer[data-paused][data-paused="true"] *');
  });
});
