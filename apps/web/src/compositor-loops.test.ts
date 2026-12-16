// #3608, R3608000: a loop that never ends sets none of PAINT_PROPS, so the compositor runs it: a paint property in a
// keyframe repaints the element every frame, forever. #7722 extends the same guard to LAYOUT_PROPS: a layout
// property in a loop lays the page out every frame, so the loop must move by translate/transform/opacity instead.
// Every stylesheet under src/ is read as text.
//
// What it cannot see: an `animation-iteration-count` set in another rule than its `animation-name`, and an animation
// set from a style attribute.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";
import { files } from "./test/sourceFiles.ts";

const SRC = dirname(fileURLToPath(import.meta.url));

const SHEETS = files(SRC, ".css").map((path) => relative(SRC, path).replaceAll("\\", "/")).sort();
const read = (sheet: string): string => readFileSync(join(SRC, sheet), "utf8");
const codeOf = (sheet: string): string => read(sheet).replace(/\/\*[\s\S]*?\*\//g, " ");

const PAINT_PROPS: readonly string[] = [
  "box-shadow",
  "filter",
  "backdrop-filter",
  "background-position",
  "background-position-x",
  "background-position-y",
  "stroke-dashoffset",
  "clip-path",
  "text-shadow",
];

/** A loop that must keep a paint property, with its reason. Empty: every loop has a compositor form. */
const ALLOWED_PAINT_LOOPS: Record<string, string> = {};

const LAYOUT_PROPS: readonly string[] = [
  "left",
  "top",
  "right",
  "bottom",
  "width",
  "height",
  "margin",
  "margin-top",
  "margin-right",
  "margin-bottom",
  "margin-left",
  "margin-inline",
  "margin-inline-start",
  "margin-inline-end",
  "margin-block",
  "margin-block-start",
  "margin-block-end",
  "padding",
  "padding-top",
  "padding-right",
  "padding-bottom",
  "padding-left",
  "padding-inline",
  "padding-inline-start",
  "padding-inline-end",
  "padding-block",
  "padding-block-start",
  "padding-block-end",
];

/** A loop that must keep a layout property, with its reason. Empty: every loop has a compositor form. */
const ALLOWED_LAYOUT_LOOPS: Record<string, string> = {};

function layers(value: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let layer = "";
  for (const char of value) {
    if (char === "(") depth += 1;
    if (char === ")") depth -= 1;
    if (char === "," && depth === 0) {
      out.push(layer.trim());
      layer = "";
    } else {
      layer += char;
    }
  }
  out.push(layer.trim());
  return out;
}

/** `value` split at its top-level semicolons: a `url(data:…;…)` keeps its own. */
function declarations(body: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let decl = "";
  for (const char of body) {
    if (char === "(") depth += 1;
    if (char === ")") depth -= 1;
    if (char === ";" && depth === 0) {
      out.push(decl);
      decl = "";
    } else {
      decl += char;
    }
  }
  out.push(decl);
  return out;
}

function keyframesOf(css: string): { name: string; body: string }[] {
  const found: { name: string; body: string }[] = [];
  for (const head of css.matchAll(/@(?:-webkit-)?keyframes\s+([\w-]+)\s*\{/g)) {
    const start = (head.index ?? 0) + head[0].length;
    let depth = 1;
    let end = start;
    while (end < css.length && depth > 0) {
      if (css[end] === "{") depth += 1;
      if (css[end] === "}") depth -= 1;
      end += 1;
    }
    found.push({ name: head[1] ?? "", body: css.slice(start, end - 1) });
  }
  return found;
}

/** Every property a keyframes' stops set, custom properties left out. */
function propsOf(body: string): Set<string> {
  const props = new Set<string>();
  for (const stop of body.matchAll(/\{([^{}]*)\}/g))
    for (const decl of declarations(stop[1] ?? "")) {
      const name = decl.slice(0, Math.max(decl.indexOf(":"), 0)).trim().toLowerCase();
      if (/^[a-z][a-z-]*$/.test(name)) props.add(name);
    }
  return props;
}

/** `layer` without its function calls: its words, the keyframes' name among them. */
function wordsOf(layer: string): string[] {
  let bare = layer;
  for (let before = ""; before !== bare; ) {
    before = bare;
    bare = bare.replace(/\([^()]*\)/g, " ");
  }
  return bare.match(/[A-Za-z_][\w-]*/g) ?? [];
}

/** Every word in the `animation` layers and `animation-name` lists that repeat forever, keyframes' names among them. */
function infiniteWords(css: string): Set<string> {
  const words = new Set<string>();
  for (const rule of css.matchAll(/\{([^{}]*)\}/g)) {
    let names: string[] = [];
    let counts: string[] = [];
    for (const decl of declarations(rule[1] ?? "")) {
      const colon = decl.indexOf(":");
      if (colon < 0) continue;
      const prop = decl.slice(0, colon).trim().toLowerCase();
      const value = decl.slice(colon + 1).replace(/!important/g, "");
      if (prop === "animation")
        for (const layer of layers(value)) if (/(?<![\w-])infinite(?![\w-])/.test(layer)) for (const word of wordsOf(layer)) words.add(word);
      if (prop === "animation-name") names = layers(value);
      if (prop === "animation-iteration-count") counts = layers(value).map((count) => count.trim().toLowerCase());
    }
    if (counts.length > 0)
      names.forEach((name, index) => {
        if (counts[index % counts.length] === "infinite") words.add(name.trim());
      });
  }
  return words;
}

function infiniteLoops(css: string): string[] {
  const infinite = infiniteWords(css);
  return [...new Set(keyframesOf(css).map((frames) => frames.name))].filter((name) => infinite.has(name)).sort();
}

/** `"<keyframes>: <property>"` for every loop in `css` that sets a paint property, `allowed` aside. */
function paintLoops(css: string, allowed: Record<string, string> = ALLOWED_PAINT_LOOPS): string[] {
  const code = css.replace(/\/\*[\s\S]*?\*\//g, " ");
  const loops = new Set(infiniteLoops(code));
  const found = new Set<string>();
  for (const frames of keyframesOf(code)) {
    if (!loops.has(frames.name) || Object.hasOwn(allowed, frames.name)) continue;
    for (const prop of propsOf(frames.body)) if (PAINT_PROPS.includes(prop)) found.add(`${frames.name}: ${prop}`);
  }
  return [...found].sort();
}

/** `"<keyframes>: <property>"` for every loop in `css` that sets a layout property, `allowed` aside. */
function layoutLoops(css: string, allowed: Record<string, string> = ALLOWED_LAYOUT_LOOPS): string[] {
  const code = css.replace(/\/\*[\s\S]*?\*\//g, " ");
  const loops = new Set(infiniteLoops(code));
  const found = new Set<string>();
  for (const frames of keyframesOf(code)) {
    if (!loops.has(frames.name) || Object.hasOwn(allowed, frames.name)) continue;
    for (const prop of propsOf(frames.body)) if (LAYOUT_PROPS.includes(prop)) found.add(`${frames.name}: ${prop}`);
  }
  return [...found].sort();
}

/** Every stylesheet's code in one text: a keyframes' name is global. */
const ALL_CSS = SHEETS.map(codeOf).join("\n");

describe("R3608000 an infinite animation moves only what the compositor moves", () => {
  it("R3608000 the guard catches an infinite shorthand loop over each paint property", () => {
    for (const prop of PAINT_PROPS) {
      const css = `@keyframes spin { from { ${prop}: none; } to { ${prop}: none; } } .x { animation: spin 1s linear infinite alternate; }`;
      expect(paintLoops(css, {}), prop).toEqual([`spin: ${prop}`]);
    }
  });

  it("R3608000 the guard catches a longhand infinite loop, and a loop whose name comes after the count", () => {
    const frames = "@keyframes pulse { 50% { box-shadow: 0 0 4px red; } }";
    expect(paintLoops(`${frames} .x { animation-name: pulse; animation-duration: 1s; animation-iteration-count: infinite; }`, {})).toEqual([
      "pulse: box-shadow",
    ]);
    expect(paintLoops(`${frames} .x { animation: 1s infinite var(--ease-in-out) pulse; }`, {})).toEqual(["pulse: box-shadow"]);
    expect(paintLoops(`${frames} .x { animation-iteration-count: infinite; animation-name: other, pulse; }`, {})).toEqual(["pulse: box-shadow"]);
  });

  it("R3608000 the guard reads a loop across layers and keyframes of other sheets, and a vendor prefix", () => {
    const frames = "@keyframes a { to { box-shadow: none; } } @keyframes b { to { opacity: 0; } }";
    expect(paintLoops(`${frames} .x { animation: b 1s infinite, a 1s 2; }`, {})).toEqual([]);
    expect(paintLoops(`${frames} .x { animation: a 1s 2, b 1s infinite; }`, {})).toEqual([]);
    expect(paintLoops(`${frames} .x { animation: a 1s 2, b 1s infinite, a calc(2s * var(--s, 1)) linear infinite; }`, {})).toEqual(["a: box-shadow"]);
    expect(paintLoops(`${frames} .x { animation-name: a, b; animation-iteration-count: 2, infinite; }`, {})).toEqual([]);
    expect(paintLoops(`${frames} .x { animation-name: a, b; animation-iteration-count: infinite, 2; }`, {})).toEqual(["a: box-shadow"]);
    expect(paintLoops(`${frames} .x { animation-name: a, b; animation-iteration-count: infinite; }`, {})).toEqual(["a: box-shadow"]);
    expect(paintLoops("@-webkit-keyframes w { to { filter: blur(1px); } } .x { animation: w 1s infinite; }", {})).toEqual(["w: filter"]);
    expect(paintLoops("@keyframes w { to { filter: blur(1px); } } @media (min-width: 1px) { .x:hover { animation: w 1s infinite; } }", {})).toEqual(["w: filter"]);
  });

  it("R3608000 the guard lets pass what is not a loop that paints", () => {
    const paint = "@keyframes a { to { box-shadow: none; filter: none; background-position: 1px 0; stroke-dashoffset: 4; clip-path: none; text-shadow: none; } }";
    expect(paintLoops(`${paint} .x { animation: a 1s linear 3; }`, {})).toEqual([]);
    expect(paintLoops(`${paint} .x { animation: a 1s linear both; }`, {})).toEqual([]);
    expect(paintLoops(`${paint} .x { animation-name: a; animation-iteration-count: 2; }`, {})).toEqual([]);
    expect(paintLoops(`${paint} .x { animation-name: a; }`, {})).toEqual([]);
    expect(paintLoops(`${paint} .x { transition: box-shadow 1s infinite; }`, {})).toEqual([]);
    const composed =
      "@keyframes c { from { transform: translateX(0); opacity: 0; scale: 1; translate: 0 0; rotate: 0deg; --glow: 1px; } to { transform: translateX(9px); opacity: 1; scale: 2; translate: 1px 0; rotate: 9deg; --glow: 2px; } } .x { animation: c 1s infinite; }";
    expect(infiniteLoops(composed)).toEqual(["c"]);
    expect(paintLoops(composed, {})).toEqual([]);
    expect(paintLoops(`/* @keyframes q { to { filter: none; } } .y { animation: q 1s infinite; } */ ${composed}`, {})).toEqual([]);
  });

  it("R3608000 a loop on the allow-list is skipped, and only that one", () => {
    const css =
      "@keyframes a { to { box-shadow: none; } } @keyframes b { to { stroke-dashoffset: 9; } } .x { animation: a 1s infinite; } .y { animation: b 1s infinite; }";
    expect(paintLoops(css, {})).toEqual(["a: box-shadow", "b: stroke-dashoffset"]);
    expect(paintLoops(css, { a: "one path, no compositor form" })).toEqual(["b: stroke-dashoffset"]);
    expect(paintLoops(css, { a: "x", b: "y" })).toEqual([]);
  });

  it("R3608000 no stylesheet loops a paint property outside the allow-list", () => {
    expect(SHEETS.length).toBeGreaterThan(40);
    // A parser that stopped reading would find none: the board's own loops are a floor.
    const loops = infiniteLoops(ALL_CSS);
    expect(loops.length).toBeGreaterThan(50);
    for (const name of [
      "glow-breathe-ready",
      "glow-breathe-condition",
      "jk-facedown-breathe",
      "jk-veil-drift",
      "cf-mythic-hand-shimmer",
      "end-turn-ready-pulse",
      "clock-pill-pulse",
      "lane-pick-breathe",
      "duos-portal-flash",
      "coach-pulse",
      "skeleton-shimmer",
      "drag-arrow-march",
      "opponent-aim-run",
    ])
      expect(loops, name).toContain(name);
    expect(paintLoops(ALL_CSS), "move transform and opacity instead, or name the loop in ALLOWED_PAINT_LOOPS with its reason").toEqual([]);
  });

  it("R3608000 every allowed loop has its reason and still loops a paint property", () => {
    const standing = paintLoops(ALL_CSS, {}).map((found) => found.split(":")[0]);
    for (const [name, reason] of Object.entries(ALLOWED_PAINT_LOOPS)) {
      expect(reason.trim().length, name).toBeGreaterThan(0);
      expect(standing, `${name} no longer loops a paint property: take it off the allow-list`).toContain(name);
    }
  });

  it("R3608000 the guard catches an infinite shorthand loop over each layout property", () => {
    for (const prop of LAYOUT_PROPS) {
      const css = `@keyframes spin { from { ${prop}: 0; } to { ${prop}: 1px; } } .x { animation: spin 1s linear infinite alternate; }`;
      expect(layoutLoops(css, {}), prop).toEqual([`spin: ${prop}`]);
    }
  });

  it("R3608000 the guard catches a longhand layout loop, and a loop whose name comes after the count", () => {
    const frames = "@keyframes slide { 50% { width: 4px; } }";
    expect(layoutLoops(`${frames} .x { animation-name: slide; animation-duration: 1s; animation-iteration-count: infinite; }`, {})).toEqual([
      "slide: width",
    ]);
    expect(layoutLoops(`${frames} .x { animation: 1s infinite var(--ease-in-out) slide; }`, {})).toEqual(["slide: width"]);
    expect(layoutLoops(`${frames} .x { animation-iteration-count: infinite; animation-name: other, slide; }`, {})).toEqual(["slide: width"]);
  });

  it("R3608000 the guard lets pass what is not a layout loop", () => {
    const layout = "@keyframes a { to { left: 0; top: 0; width: 1px; margin-top: 1px; padding-left: 1px; } }";
    expect(layoutLoops(`${layout} .x { animation: a 1s linear 3; }`, {})).toEqual([]);
    expect(layoutLoops(`${layout} .x { animation: a 1s linear both; }`, {})).toEqual([]);
    expect(layoutLoops(`${layout} .x { animation-name: a; animation-iteration-count: 2; }`, {})).toEqual([]);
    expect(layoutLoops(`${layout} .x { animation-name: a; }`, {})).toEqual([]);
    expect(layoutLoops(`${layout} .x { transition: left 1s; }`, {})).toEqual([]);
    const composed =
      "@keyframes c { from { transform: translateX(0); opacity: 0; scale: 1; translate: 0 0; rotate: 0deg; --pad: 1px; } to { transform: translateX(9px); opacity: 1; scale: 2; translate: 1px 0; rotate: 9deg; --pad: 2px; } } .x { animation: c 1s infinite; }";
    expect(infiniteLoops(composed)).toEqual(["c"]);
    expect(layoutLoops(composed, {})).toEqual([]);
    expect(layoutLoops(`/* @keyframes q { to { left: 0; } } .y { animation: q 1s infinite; } */ ${composed}`, {})).toEqual([]);
  });

  it("R3608000 a layout loop on the allow-list is skipped, and only that one", () => {
    const css =
      "@keyframes a { to { left: 0; } } @keyframes b { to { width: 9px; } } .x { animation: a 1s infinite; } .y { animation: b 1s infinite; }";
    expect(layoutLoops(css, {})).toEqual(["a: left", "b: width"]);
    expect(layoutLoops(css, { a: "one path, no compositor form" })).toEqual(["b: width"]);
    expect(layoutLoops(css, { a: "x", b: "y" })).toEqual([]);
  });

  it("R3608000 no stylesheet loops a layout property outside the allow-list", () => {
    expect(layoutLoops(ALL_CSS), "move translate and opacity instead, or name the loop in ALLOWED_LAYOUT_LOOPS with its reason").toEqual([]);
  });

  it("R3608000 every allowed loop has its reason and still loops a layout property", () => {
    const standing = layoutLoops(ALL_CSS, {}).map((found) => found.split(":")[0]);
    for (const [name, reason] of Object.entries(ALLOWED_LAYOUT_LOOPS)) {
      expect(reason.trim().length, name).toBeGreaterThan(0);
      expect(standing, `${name} no longer loops a layout property: take it off the allow-list`).toContain(name);
    }
  });
});
