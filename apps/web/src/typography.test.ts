// #2123 (part of #2036): tabular numbers and balanced headlines across the menus. The sheets are read
// as text (Vitest stubs CSS imports) and parsed with `fx/css.test.ts`'s parser, copied below. Card
// faces get neither: `cards/fit.ts` fits their text.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const SRC = dirname(fileURLToPath(import.meta.url));

type Rule = { selectors: string[]; decls: Map<string, string>; media: string | null };
type Sheet = { rules: Rule[]; keyframes: Set<string>; text: string };

function closingBrace(src: string, open: number): number {
  let depth = 0;
  for (let i = open; i < src.length; i += 1) {
    const ch = src[i];
    if (ch === "{") depth += 1;
    else if (ch === "}") {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return src.length;
}

/** Splits on `sep` at bracket depth 0, so `:is(a, b)` and `rgb(1, 2, 3)` stay whole. */
function splitTop(text: string, sep: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    if (ch === "(" || ch === "[") depth += 1;
    else if (ch === ")" || ch === "]") depth -= 1;
    else if (ch === sep && depth === 0) {
      out.push(text.slice(start, i));
      start = i + 1;
    }
  }
  out.push(text.slice(start));
  return out.map((part) => part.trim()).filter((part) => part !== "");
}

function parseDecls(text: string): Map<string, string> {
  const decls = new Map<string, string>();
  for (const part of splitTop(text, ";")) {
    const colon = part.indexOf(":");
    if (colon <= 0) continue;
    decls.set(part.slice(0, colon).trim().toLowerCase(), part.slice(colon + 1).trim().replace(/\s+/g, " "));
  }
  return decls;
}

/** Native nesting: `&` stands for the parent, and a bare child selector is a descendant of it. */
function nest(parents: readonly string[] | null, selectors: readonly string[]): string[] {
  if (parents === null) return [...selectors];
  return parents.flatMap((parent) =>
    selectors.map((child) => (child.includes("&") ? child.replaceAll("&", parent) : `${parent} ${child}`)),
  );
}

function walk(src: string, media: string | null, parents: string[] | null, sheet: Sheet): string {
  let flat = "";
  let i = 0;
  while (i < src.length) {
    const open = src.indexOf("{", i);
    if (open < 0) {
      flat += src.slice(i);
      break;
    }
    const head = src.slice(i, open);
    const cut = Math.max(head.lastIndexOf(";"), head.lastIndexOf("}"));
    flat += head.slice(0, cut + 1);
    const prelude = head.slice(cut + 1).trim();
    const close = closingBrace(src, open);
    const body = src.slice(open + 1, close);
    if (/^@(-webkit-)?keyframes\s/.test(prelude)) {
      sheet.keyframes.add(prelude.replace(/^@(-webkit-)?keyframes\s+/, "").trim());
    } else if (prelude.startsWith("@media")) {
      walk(body, prelude, parents, sheet);
    } else if (prelude.startsWith("@")) {
      walk(body, media, parents, sheet);
    } else {
      const selectors = nest(parents, splitTop(prelude, ","));
      const own = walk(body, media, selectors, sheet);
      sheet.rules.push({ selectors, decls: parseDecls(own), media });
    }
    i = close + 1;
  }
  return flat;
}

function parseSheet(css: string): Sheet {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const sheet: Sheet = { rules: [], keyframes: new Set(), text };
  walk(text, null, null, sheet);
  return sheet;
}

/**
 * Whitespace collapsed to one space; the operator and bracket shapes are tightened below (#4009:
 * the adjacent quantifiers rescan from every position).
 */
function collapseSpaces(value: string): string {
  let out = "";
  let i = 0;
  while (i < value.length) {
    const char = value.charAt(i);
    if (/\s/.test(char)) {
      out += " ";
      while (i < value.length && /\s/.test(value.charAt(i))) i++;
    } else {
      out += char;
      i++;
    }
  }
  return out;
}

/**
 * Whitespace touching any of `chars` dropped, as the `\s*([>,+~=])\s*` to `"$1"` rewrite does
 * (#4009).
 */
function tightenAround(value: string, chars: string): string {
  let out = "";
  let i = 0;
  while (i < value.length) {
    const char = value.charAt(i);
    if (/\s/.test(char)) {
      let end = i;
      while (end < value.length && /\s/.test(value.charAt(end))) end++;
      const left = i > 0 && chars.includes(value.charAt(i - 1));
      const right = end < value.length && chars.includes(value.charAt(end));
      if (!left && !right) out += value.slice(i, end);
      i = end;
    } else {
      out += char;
      i++;
    }
  }
  return out;
}

/**
 * Whitespace directly before any of `chars` dropped, as `/\s+\)/g` with `")"` does (#4009).
 */
function dropWsBefore(value: string, chars: string): string {
  let out = "";
  let i = 0;
  while (i < value.length) {
    const char = value.charAt(i);
    if (/\s/.test(char)) {
      let end = i;
      while (end < value.length && /\s/.test(value.charAt(end))) end++;
      if (end >= value.length || !chars.includes(value.charAt(end))) out += value.slice(i, end);
      i = end;
    } else {
      out += char;
      i++;
    }
  }
  return out;
}

function normSelector(selector: string): string {
  return dropWsBefore(
    dropWsBefore(
      tightenAround(collapseSpaces(selector.replace(/['"]/g, "")), ">,+~=").replace(/\(\s+/g, "(").replace(/\[\s+/g, "["),
      ")",
    ),
    "]",
  ).trim();
}

function sheet(path: string): Sheet {
  return parseSheet(readFileSync(join(SRC, path), "utf8"));
}

/** The declarations every rule listing `selector` gives it, later rules winning. */
function declsFor(parsed: Sheet, selector: string): Map<string, string> {
  const wanted = normSelector(selector);
  const merged = new Map<string, string>();
  for (const rule of parsed.rules) {
    if (rule.selectors.some((s) => normSelector(s) === wanted)) for (const [k, v] of rule.decls) merged.set(k, v);
  }
  return merged;
}

/** Every stylesheet under src/, walked as cursors.test.ts walks them. */
function cssFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" ? [] : cssFiles(path);
    return name.endsWith(".css") ? [path] : [];
  });
}

/** Each number that changes in place or stands in a column, by the sheet that draws it. */
const TABULAR: Readonly<Record<string, readonly string[]>> = {
  "game/clock.css": [".clock-digits"],
  "shop/shop.css": [".shop-wallet"],
  "shop/cosmetics-tokens.css": [".token-held", ".cosmetic-packs-held"],
  "shop/pack-grid.css": [
    ".shop-tile__price",
    ".shop-tile__badge",
    ".shop-detail__total",
    ".shop-qty__step",
    ".shop-qty__quick",
  ],
  "packs/packs.css": [".packs-held"],
  "economy/economy.css": [".fill-bar__caption"],
  "economy/xp.css": [".xp-reveal__level", ".xp-reveal__quest-pay"],
  "collection/collection.css": [".tavern.app-shell .collection-list"],
  "collection/browse.css": [".collection-screen .collection-count", ".collection-screen .collection-set", ".collection-screen .collection-deck-tile__count"],
  "routes/leaderboard.css": [".tavern.app-shell.leaderboard-screen ol", ".tavern.app-shell.leaderboard-screen ul"],
  "routes/stats.css": [".stats-table", ".stats-grid-figures dd", ".stats-pager-page"],
};

/** The headings, the dialog and toast titles that are not headings, and the result's word. */
const BALANCED = [
  "h1", "h2", "h3", ".prompt-title", ".hero-inspect-title", ".challenge-toast__text", ".draw-toast__line", ".result-overlay__word",
];

/** A card face's selectors: the face `.cf` and its parts `.cf-*` (cards/CardFace.tsx). */
const CARD_FACE = /\.cf(?![\w-])|\.cf-[\w-]/;

/** The card-face rules that set font-variant-numeric before #2123 (sorted). */
const FACE_NUMERIC = [
  "cards/cards.css: .cf .cf-num",
  "cards/cards.css: .cf .cost-gem",
  "cards/cards.css: .cf .stat",
  "cards/cardstate.css: .cf .cf-state-text",
];

/** #5013: the selectors each sheet sets in capitals; a sheet that drops one lowers its number, and none gains one. */
const UPPERCASE: Readonly<Record<string, number>> = { "cards/cards.css": 6, "index.css": 11 };
/** #5013: the most selectors set in capitals, in all. */
const UPPERCASE_MAX = 20;
/** #5013: the one letter-spacing of index.css's small-caps labels. */
const CAPS_TRACKING = "0.08em";

/** #5013: the game's words set in the display face, by the sheet that sets them. */
const DISPLAY: Readonly<Record<string, readonly string[]>> = {
  "index.css": ["h1", "h2", "h3", ".prompt-title", ".hero-inspect-title"],
  "game/animations.css": [".result-overlay__word"],
  "game/showcase/showcase.css": [".showcase-ribbon", ".chaos-banner-title"],
  "fx/fx.css": [".fx-banner", ".fx-result::after", ".fx-chaos"],
  "cards/cards.css": [".cf .card-name", ".cf .card-text"],
};

/** A rule's face: its `font-family`, or the family that ends its `font` shorthand. */
const faceOf = (decls: Map<string, string>): string | undefined => decls.get("font-family") ?? /(var\(--font-[a-z-]+\))\s*$/.exec(decls.get("font") ?? "")?.[1];

const isUppercase = (rule: Rule): boolean => rule.decls.get("text-transform") === "uppercase";

describe("#2123 tabular numbers", () => {
  for (const [path, selectors] of Object.entries(TABULAR)) {
    it(`#2123 ${path} draws its counts, prices and figures in tabular numbers`, () => {
      const parsed = sheet(path);
      for (const selector of selectors) {
        expect(declsFor(parsed, selector).get("font-variant-numeric"), selector).toBe("tabular-nums");
      }
    });
  }
});

describe("#2123 balanced headlines", () => {
  const index = sheet("index.css");

  it("#2123 index.css balances every heading, the dialog and toast titles and the result's word", () => {
    for (const selector of BALANCED) expect(declsFor(index, selector).get("text-wrap-style"), selector).toBe("balance");
  });

  it("#2123 index.css wraps paragraphs pretty, before the titles, so a title that is a <p> still balances", () => {
    expect(declsFor(index, "p").get("text-wrap-style")).toBe("pretty");
    const at = (selector: string, value: string): number =>
      index.rules.findIndex(
        (rule) => rule.selectors.some((s) => normSelector(s) === selector) && rule.decls.get("text-wrap-style") === value,
      );
    expect(at("p", "pretty")).toBeGreaterThanOrEqual(0);
    expect(at(".prompt-title", "balance")).toBeGreaterThan(at("p", "pretty"));
  });

  it("#2123 index.css sets only the style half, so a white-space: nowrap an element inherits still holds", () => {
    const offenders = index.rules.filter((rule) => rule.decls.has("text-wrap") || rule.decls.has("text-wrap-mode"));
    expect(offenders.map((rule) => rule.selectors.join(", "))).toEqual([]);
  });
});

describe("#2123 card faces keep the wrap and the figures cards/fit.ts measures", () => {
  const faceRules = cssFiles(SRC).flatMap((path) =>
    parseSheet(readFileSync(path, "utf8")).rules.flatMap((rule) => {
      const faces = rule.selectors.filter((selector) => CARD_FACE.test(selector));
      return faces.length === 0 ? [] : [{ where: `${relative(SRC, path)}: ${faces.join(", ")}`, decls: rule.decls }];
    }),
  );

  it("#2123 the scan reaches the card faces' rules", () => {
    expect(faceRules.length).toBeGreaterThan(100);
  });

  it("#2123 no card-face selector sets text-wrap", () => {
    const offenders = faceRules.filter(({ decls }) => [...decls.keys()].some((name) => name.startsWith("text-wrap")));
    expect(offenders.map(({ where }) => where)).toEqual([]);
  });

  it("#2123 no card-face selector gets a font-variant-numeric it did not have", () => {
    const setting = faceRules.filter(({ decls }) => decls.has("font-variant-numeric")).map(({ where }) => where);
    expect(setting.sort()).toEqual(FACE_NUMERIC);
  });
});

describe("#5013 few capitals", () => {
  it("#5013 each sheet sets capitals on no more selectors than UPPERCASE allows, UPPERCASE_MAX in all", () => {
    const counts: Record<string, number> = {};
    for (const path of cssFiles(SRC)) {
      const count = parseSheet(readFileSync(path, "utf8"))
        .rules.filter(isUppercase)
        .reduce((sum, rule) => sum + rule.selectors.length, 0);
      if (count > 0) counts[relative(SRC, path).replaceAll("\\", "/")] = count;
    }
    expect(counts, "set a label in sentence case, or add it to index.css's small-caps rule").toEqual(UPPERCASE);
    expect(Object.values(UPPERCASE).reduce((sum, count) => sum + count, 0)).toBeLessThanOrEqual(UPPERCASE_MAX);
  });

  it("#5013 the small-caps labels share index.css's one rule at one letter-spacing, and the rest are card faces", () => {
    const labels = sheet("index.css").rules.filter(isUppercase);
    expect(labels).toHaveLength(1);
    expect(labels[0]?.decls.get("letter-spacing")).toBe(CAPS_TRACKING);
    const faces = sheet("cards/cards.css").rules.filter(isUppercase).flatMap((rule) => rule.selectors);
    expect(faces.length).toBeGreaterThan(0);
    for (const selector of faces) expect(selector, "a card face's printed inscription").toMatch(CARD_FACE);
  });
});

describe("#5013 the game's words in the display face", () => {
  for (const [path, selectors] of Object.entries(DISPLAY)) {
    it(`#5013 ${path} sets its titles, names and rules text in --font-display`, () => {
      const parsed = sheet(path);
      for (const selector of selectors) expect(faceOf(declsFor(parsed, selector)), selector).toBe("var(--font-display)");
    });
  }
});

/**
 * #5748, #5759: iOS Safari zooms into a focused field under 16 px and stays zoomed, so the fields a phone or a finger
 * meets are --type-lg there: the searches (#5748), then the chat's box, the challenge and daily dialogs' menus, Join by
 * code, the sandbox's fields, the dungeon's seed and the other filter, picker and report menus (#5759).
 */
const NO_ZOOM_FIELDS: Readonly<Record<string, readonly string[]>> = {
  "game/deckbuilder/deckbuilder.css": [".db-search", ".db-sort-select"],
  "routes/stats.css": [".stats-search-input"],
  "together/together.css": [
    ".chat-panel__compose input",
    ".chat-message__report select",
    ".dialog.together-dialog .lobby-select",
    ".challenge-toast__pick .lobby-select",
    ".together-field",
  ],
  "daily/daily.css": [".dialog.daily-dialog .lobby-select"],
  "lobby/lobby.css": [".lobby-panel__row input", ".lobby-join-card .lobby-select"],
  "practice/sandbox.css": [".sandbox-panel__input", ".sandbox-panel__select", ".sandbox-panel__number"],
  "dungeon/dungeon.css": [".dungeon-seed-input"],
  "game/leanNewest.css": [".lean-newest__input"],
  "tabs/tabs.css": [".stats-select"],
  "dungeon/stats/dungeon-stats.css": [".dungeon-stats .dungeon-stats__select"],
  "settings/settings.css": [".settings-select"],
  "audio/audio.css": [".audio-controls__row select"],
  "replay/replay.css": [".replay-gif-panel select"],
  "shop/cosmetics-tokens.css": [".chase-tile__cards select"],
};

describe("#5748 #5759 the fields a touch screen focuses are 16 px, the size under which iOS zooms in", () => {
  for (const [path, selectors] of Object.entries(NO_ZOOM_FIELDS)) {
    it(`#5748 #5759 ${path} sets ${selectors.join(" and ")} to --type-lg under a coarse pointer`, () => {
      const parsed = sheet(path);
      for (const selector of selectors) {
        const touch = parsed.rules.filter(
          (rule) => rule.media?.includes("(pointer: coarse)") === true && rule.selectors.some((s) => normSelector(s) === selector),
        );
        expect(touch.map((rule) => rule.decls.get("font-size")), selector).toContain("var(--type-lg)");
      }
    });
  }
});
