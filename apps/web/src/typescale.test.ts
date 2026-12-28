// #2107: the board's text takes its sizes from one type scale, typescale.css, and its faces from
// fonts.css's four families. R8857001: so does every other sheet's, and its weights and tracking too; no
// stylesheet states its own.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";
import { files } from "./test/sourceFiles.ts";

const SRC = dirname(fileURLToPath(import.meta.url));

/** A new step raises this in the same change. */
const TYPE_MAX = 12;
/** The step the page's `body` is set in (#5013), at least BODY_MIN_PX. */
const BODY_STEP = "lg";
/** The step `.app-shell--wide` sets the board in; every other step's em form is a fraction of it. */
const BOARD_STEP = "md";
/** The smallest the page's body may be set in (#5013). */
const BODY_MIN_PX = 15;
/** The smallest step a sheet outside cards/ may name (#5013); card faces keep the steps under it. */
const OFF_FACE_MIN_PX = 11;
/** R8857001: the most weights and letter spacings the client has; one more raises its number in the same change. */
const WEIGHTS_MAX = 6;
const TRACKINGS_MAX = 6;
/** R8857001: the largest floor a card face's text stops shrinking at; past it, name a step. */
const CARD_FLOOR_MAX_PX = 9;
/** The faces a stylesheet may name: fonts.css's four families (R2715002), or its parent's. */
const FAMILIES = [
  "inherit",
  "var(--font-display)",
  "var(--font-text)",
  // R9598000: the device's own faces, for a list that names languages.
  "var(--font-system)",
  "var(--font-mono)",
  "var(--font-signature)",
  // R2715002: the sets' signature hands, which only a Mythic full art's signature is set in.
  "var(--font-signature-brush)",
  "var(--font-signature-copperplate)",
  "var(--font-signature-flourish)",
  "var(--font-signature-ink)",
  "var(--font-signature-tag)",
  "var(--font-signature-marker)",
];

const STEP = /var\(--type-[a-z0-9]+(?:-em)?\)/;
const FLUID_UNITS = ["vw", "vh", "vmin", "vmax", "dvh", "svh", "lvh", "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax"];

/** `value` without its `<number><fluid-unit>` terms (#4009). */
function stripFluid(value: string): string {
  let out = "";
  let at = 0;
  while (at < value.length) {
    let i = at;
    let numEnd = -1;
    if (/[0-9]/.test(value.charAt(i))) {
      while (i < value.length && /[0-9]/.test(value.charAt(i))) i++;
      if (value.charAt(i) === "." && /[0-9]/.test(value.charAt(i + 1))) {
        i++;
        while (i < value.length && /[0-9]/.test(value.charAt(i))) i++;
      }
      numEnd = i;
    } else if (value.charAt(i) === "." && /[0-9]/.test(value.charAt(i + 1))) {
      i += 2;
      while (i < value.length && /[0-9]/.test(value.charAt(i))) i++;
      numEnd = i;
    }
    if (numEnd !== -1) {
      const unit = FLUID_UNITS.find((name) => value.startsWith(name, numEnd));
      if (unit !== undefined && (numEnd + unit.length >= value.length || !/\w/.test(value.charAt(numEnd + unit.length)))) {
        at = numEnd + unit.length;
        continue;
      }
    }
    out += value.charAt(at);
    at++;
  }
  return out;
}
const KEYWORD = /\b(?:xx-small|x-small|small|medium|large|x-large|xx-large|xxx-large|smaller|larger)\b/;

function offScale(css: string): string[] {
  const code = css.replace(/\/\*[\s\S]*?\*\//g, " ");
  const found: string[] = [];
  for (const match of code.matchAll(/(?<![\w-])font-size\s*:\s*([^;}]+)/g)) {
    const value = (match[1] ?? "").trim();
    // A property an effect sets (`--fx-w`) may carry the box it falls back to.
    const rest = stripFluid(value.replace(/var\(--[a-z0-9-]+(?:, \d+px)?\)/g, "")).replace(/\* 0?\.?\d+\b(?![\w%])/g, "");
    if (value !== "inherit" && (!STEP.test(value) || /\d/.test(rest) || KEYWORD.test(rest))) found.push(`font-size: ${value}`);
  }
  for (const match of code.matchAll(/(?<![\w-])font-family\s*:\s*([^;}]+)/g)) {
    const value = (match[1] ?? "").trim();
    if (!FAMILIES.includes(value)) found.push(`font-family: ${value}`);
  }
  for (const match of code.matchAll(/(?<![\w-])font\s*:\s*([^;}]+)/g)) {
    const value = (match[1] ?? "").trim();
    if (value !== "inherit") found.push(`font: ${value.replace(/\s+/g, " ")}`);
  }
  return found;
}

/**
 * R8857001: a card face's sizes. The face is one picture at every size, so a sheet in cards/ may also size text as
 * a share of the card (container units, `em`, a plain factor), down to a `--card-floor-*`; never in px or rem.
 */
function offFace(css: string): string[] {
  return offScale(css).filter((declaration) => !declaration.startsWith("font-size: ") || /\d(?:px|rem|pt)\b/.test(declaration) || KEYWORD.test(declaration));
}

/** R8857001: the weights and letter spacings `css` states itself. A `var()`'s fallback is a token too. */
function ownWeights(css: string): string[] {
  const code = css.replace(/\/\*[\s\S]*?\*\//g, " ");
  const found: string[] = [];
  for (const match of code.matchAll(/(?<![\w-])font-weight\s*:\s*([^;}]+)/g)) {
    const value = (match[1] ?? "").trim();
    if (!/^(?:inherit|var\(--weight-[a-z]+\)|var\(--[a-z-]+, var\(--weight-[a-z]+\)\))$/.test(value)) found.push(`font-weight: ${value}`);
  }
  for (const match of code.matchAll(/(?<![\w-])letter-spacing\s*:\s*([^;}]+)/g)) {
    const value = (match[1] ?? "").trim();
    if (!/^(?:inherit|normal|var\(--tracking-[a-z]+\)|var\(--[a-z-]+, 0\))$/.test(value)) found.push(`letter-spacing: ${value}`);
  }
  for (const match of code.matchAll(/(?<![\w-])text-transform\s*:\s*([^;}]+)/g)) {
    const value = (match[1] ?? "").trim();
    if (!["none", "inherit", "uppercase"].includes(value)) found.push(`text-transform: ${value}`);
  }
  return found;
}

const SHEETS = files(SRC, ".css").map((path) => relative(SRC, path).replaceAll("\\", "/")).sort();
const read = (sheet: string): string => readFileSync(join(SRC, sheet), "utf8");

/** The two sheets that declare the tokens. */
const STYLED = SHEETS.filter((sheet) => sheet !== "fonts.css" && sheet !== "typescale.css");

/** Each line's captures, `pattern` being the line without its `m` flag (#4009). */
function tokenCaptures(text: string, pattern: RegExp): string[][] {
  const out: string[][] = [];
  for (const line of text.split("\n")) {
    const match = pattern.exec(line);
    if (match !== null) out.push(match.slice(1).map((group) => group ?? ""));
  }
  return out;
}

const STEPS = tokenCaptures(read("typescale.css"), /^\s*--type-([a-z0-9]+):\s*(\d+)px;$/).map(([name = "", px = ""]) => ({
  name,
  px: Number(px),
}));
const EM_FORMS = tokenCaptures(read("typescale.css"), /^\s*--type-([a-z0-9]+)-em:\s*calc\((\d+)em \/ (\d+)\);$/).map(
  ([name = "", px = "", over = ""]) => ({ name, px: Number(px), over: Number(over) }),
);

const OTHER_TOKEN = /^\s*--(?:card-floor-[a-z]+:\s*[\d.]+px|weight-[a-z]+:\s*\d+|tracking-[a-z]+:\s*-?[\d.]+em);$/;
const tokensOf = (pattern: RegExp): { name: string; value: number }[] =>
  tokenCaptures(read("typescale.css"), pattern).map(([name = "", value = ""]) => ({ name, value: Number(value) }));
const WEIGHTS = tokensOf(/^\s*(--weight-[a-z]+):\s*(\d+);$/);
const TRACKINGS = tokensOf(/^\s*(--tracking-[a-z]+):\s*(-?[\d.]+)em;$/);
const FLOORS = tokensOf(/^\s*(--card-floor-[a-z]+):\s*([\d.]+)px;$/);

describe("#2107 the type scale", () => {
  it("#2107 typescale.css names at most TYPE_MAX sizes in px, smallest first, each but the board's with its em form, and nothing else", () => {
    const sizes = STEPS.map((step) => step.px);
    expect(STEPS.length).toBeGreaterThan(0);
    expect(STEPS.length).toBeLessThanOrEqual(TYPE_MAX);
    expect(new Set(sizes).size, "two names for one size").toBe(sizes.length);
    expect(sizes).toEqual([...sizes].sort((a, b) => a - b));
    const board = STEPS.find((step) => step.name === BOARD_STEP)?.px;
    expect(board).toBeDefined();
    expect(EM_FORMS).toEqual(STEPS.filter((step) => step.name !== BOARD_STEP).map((step) => ({ name: step.name, px: step.px, over: board })));
    const text = read("typescale.css").replace(/\/\*[\s\S]*?\*\//g, "");
    // Token lines blanked (#4009).
    const rest = text
      .split("\n")
      .map((line) =>
        /^\s*--type-[a-z0-9]+:\s*\d+px;$/.test(line) || /^\s*--type-[a-z0-9]+-em:\s*calc\(\d+em \/ \d+\);$/.test(line) || OTHER_TOKEN.test(line)
          ? ""
          : line,
      )
      .join("\n");
    expect(rest.replace(/\s+/g, "")).toBe(":root{}");
    expect(read("index.css")).toMatch(/^@import "\.\/fonts\.css";\n@import "\.\/palette\.css";\n@import "\.\/typescale\.css";\n/);
  });

  it("#2107 #5013 the page's body is set in the body step and the board in the board step, which the em forms are fractions of", () => {
    const css = read("index.css");
    expect(css).toMatch(new RegExp(`\\nbody \\{[^}]*\\n {2}font-family: var\\(--font-text\\);\\n {2}font-size: var\\(--type-${BODY_STEP}\\);`));
    expect(css).toMatch(new RegExp(`\\n\\.app-shell\\.app-shell--wide \\{[^}]*\\n {2}font-size: var\\(--type-${BOARD_STEP}\\);`));
  });

  it("#5013 the body step is at least BODY_MIN_PX", () => {
    const body = STEPS.find((step) => step.name === BODY_STEP)?.px;
    expect(body).toBeDefined();
    expect(body).toBeGreaterThanOrEqual(BODY_MIN_PX);
  });

  it("#5013 no sheet outside cards/ names a step under OFF_FACE_MIN_PX", () => {
    const px = new Map(STEPS.map((step) => [step.name, step.px]));
    const offenders = SHEETS.filter((sheet) => !sheet.startsWith("cards/")).flatMap((sheet) =>
      [...read(sheet).replace(/\/\*[\s\S]*?\*\//g, " ").matchAll(/var\(--type-([a-z0-9]+)(?:-em)?\)/g)]
        .filter((match) => (px.get(match[1] ?? "") ?? 0) < OFF_FACE_MIN_PX)
        .map((match) => `${sheet}: ${match[0]}`),
    );
    expect(offenders, "a card face's small steps stay on the card; take --type-xs or larger").toEqual([]);
  });

  it("#2107 every var(--type-…) names a step, only typescale.css declares one, and only fonts.css declares a family", () => {
    const names = new Set([...STEPS.map((step) => `--type-${step.name}`), ...EM_FORMS.map((form) => `--type-${form.name}-em`)]);
    for (const sheet of SHEETS) {
      const css = read(sheet);
      for (const match of css.matchAll(/var\((--type-[a-z0-9-]+)\)/g)) expect(names.has(match[1] ?? ""), `${sheet}: ${match[0]}`).toBe(true);
      if (sheet !== "typescale.css") expect(css, sheet).not.toMatch(/--type-[a-z0-9-]+\s*:/);
      if (sheet !== "fonts.css") expect(css, sheet).not.toMatch(/--font-[a-z0-9-]+\s*:/);
    }
    const [own = "", ...languages] = read("fonts.css").split(/^(?=\[lang="[a-zA-Z-]+"\] \{$)/m);
    const tokens = (css: string): (string | undefined)[] => tokenCaptures(css, /^\s*(--font-[a-z0-9-]+):/).map(([name]) => name);
    // R9598000: a language that names faces of its own states both stacks, and only those.
    const stacks = languages.filter((block) => tokens(block).length > 0);
    expect(stacks.map((block) => /^\[lang="([^"]+)"\]/.exec(block)?.[1])).toEqual(["zh-CN", "zh-TW", "ja", "ko"]);
    for (const block of stacks) {
      expect(tokens(block)).toEqual(["--font-display", "--font-text"]);
      // Whole, after the web faces and their fallbacks: a `var()` would keep the page's under a nested `lang`.
      expect(block).toMatch(/--font-display: "Alegreya", "Alegreya Fallback", "Hieroglyphs Fallback", [^;]*, Georgia, serif;/);
      expect(block).toMatch(/--font-text: "Inter", "Inter Fallback", "Hieroglyphs Fallback", [^;]*, sans-serif;/);
    }
    expect(tokens(own)).toEqual([
      "--font-display",
      "--font-text",
      "--font-system",
      "--font-mono",
      "--font-signature",
      "--font-signature-brush",
      "--font-signature-copperplate",
      "--font-signature-flourish",
      "--font-signature-ink",
      "--font-signature-tag",
      "--font-signature-marker",
    ]);
  });

  it("R5264500 the display and text stacks reach a face for the Egyptian Hieroglyphs block, for its code points alone (FvH #84 𓃠)", () => {
    const fonts = read("fonts.css").replace(/\/\*[\s\S]*?\*\//g, " ");
    const face = [...fonts.matchAll(/@font-face\s*\{([^}]*)\}/g)].map((match) => match[1] ?? "").find((body) => body.includes('"Hieroglyphs Fallback"'));
    expect(face).toBeDefined();
    expect(face).toMatch(/unicode-range:\s*U\+13000-1345F;/);
    expect(face).toContain('local("Noto Sans Egyptian Hieroglyphs")');
    expect(face).toContain('local("Segoe UI Historic")');
    const name = "𓃠".codePointAt(0) ?? 0;
    expect(name >= 0x13000 && name <= 0x1345f).toBe(true);
    for (const token of ["--font-display", "--font-text"]) {
      const stack = new RegExp(`${token}:\\s*([^;]+);`).exec(fonts)?.[1] ?? "";
      const families = stack.split(",").map((family) => family.trim());
      // After the web face's metric-matched fallback, so Latin text measures as before.
      expect(families.indexOf('"Hieroglyphs Fallback"'), token).toBe(2);
    }
  });
});

describe("#2107 no one-off sizes or faces", () => {
  it("R8857001 no stylesheet states a size but the scale's, a face but the four families, or a card size in px", () => {
    expect(STYLED.length).toBeGreaterThan(100);
    const found = STYLED.flatMap((sheet) =>
      (sheet.startsWith("cards/") ? offFace(read(sheet)) : offScale(read(sheet))).map((declaration) => `${sheet}: ${declaration}`),
    );
    expect(found, "name a step (typescale.css) or a family (fonts.css) instead").toEqual([]);
  });

  it("R8857001 no stylesheet states a weight, a letter spacing or a letter case of its own", () => {
    const found = STYLED.flatMap((sheet) => ownWeights(read(sheet)).map((declaration) => `${sheet}: ${declaration}`));
    expect(found, "name a --weight-* or a --tracking-* (typescale.css) instead").toEqual([]);
  });

  it("R8857001 the weights, spacings and card floors are few, in order, and every one named exists", () => {
    for (const [tokens, max] of [
      [WEIGHTS, WEIGHTS_MAX],
      [TRACKINGS, TRACKINGS_MAX],
    ] as const) {
      const values = tokens.map((token) => token.value);
      expect(values.length).toBeGreaterThan(0);
      expect(values.length).toBeLessThanOrEqual(max);
      expect(values).toEqual([...new Set(values)].sort((a, b) => a - b));
    }
    for (const floor of FLOORS) expect(floor.value, floor.name).toBeLessThanOrEqual(CARD_FLOOR_MAX_PX);
    const names = new Set([...WEIGHTS, ...TRACKINGS, ...FLOORS].map((token) => token.name));
    for (const sheet of STYLED) {
      const css = read(sheet);
      for (const match of css.matchAll(/var\((--(?:weight|tracking|card-floor)-[a-z]+)/g)) expect(names.has(match[1] ?? ""), `${sheet}: ${match[0]}`).toBe(true);
      expect(css, sheet).not.toMatch(/--(?:weight|tracking|card-floor)-[a-z]+\s*:/);
      if (!sheet.startsWith("cards/")) expect(css, sheet).not.toContain("--card-floor-");
    }
  });

  it("R8857001 the guards flag what a sheet states itself and pass a token", () => {
    expect(offScale(".a { font-size: 13px; }")).toHaveLength(1);
    expect(offScale(".a { font-size: 0.9em; }")).toHaveLength(1);
    expect(offScale(".a { font-size: clamp(var(--type-lg), 4vw, var(--type-2xl)); }")).toEqual([]);
    expect(offFace(".a { font-size: max(7px, 8cqmin); }")).toHaveLength(1);
    expect(offFace(".a { font-size: max(var(--card-floor-mark), 8cqmin); }")).toEqual([]);
    expect(ownWeights(".a { font-weight: 650; letter-spacing: 0.03em; text-transform: capitalize; }")).toHaveLength(3);
    expect(ownWeights(".a { font-weight: var(--weight-bold); letter-spacing: normal; }")).toEqual([]);
  });

  it("#2107 the board's components set no size or face inline", () => {
    const components = files(join(SRC, "game"), ".tsx").filter((path) => !path.endsWith(".test.tsx"));
    expect(components.length).toBeGreaterThan(20);
    for (const path of components) expect(readFileSync(path, "utf8"), relative(SRC, path)).not.toMatch(/\bfont(?:Size|Family)\b|\bfont-(?:size|family)\b/);
  });
});
