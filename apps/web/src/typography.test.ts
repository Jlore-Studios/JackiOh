// #2123 (part of #2036): tabular numbers and balanced headlines in the menus. Sheets are read as text (Vitest stubs
// CSS imports) with `fx/css.test.ts`'s parser, copied below. Card faces get neither, bar the figures and keyword chips listed in FACE_NUMERIC: `cards/fit.ts` fits their text.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";
import { describe, expect, it } from "vitest";
import { cssFiles, files } from "./test/sourceFiles.ts";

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

/** Whitespace collapsed to one space (#4009: adjacent quantifiers rescan). */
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

/** Whitespace touching any of `chars` dropped (#4009). */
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

/** Whitespace directly before any of `chars` dropped (#4009). */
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

function declsFor(parsed: Sheet, selector: string): Map<string, string> {
  const wanted = normSelector(selector);
  const merged = new Map<string, string>();
  for (const rule of parsed.rules) {
    if (rule.selectors.some((s) => normSelector(s) === wanted)) for (const [k, v] of rule.decls) merged.set(k, v);
  }
  return merged;
}

const TABULAR: Readonly<Record<string, readonly string[]>> = {
  "game/clock.css": [".clock-digits"],
  "game/board.css": [
    ".power-x",
    ".hero-tray .hero-counter .hero-counter-n",
    ".turn-plate-number",
    ".counter",
    // #9858: the last numbers that change in place.
    ".black-hole-count",
    ".pile-cap",
    ".pile-marked",
    ".damage-pop",
    ".heal-pop",
    ".loss-pop",
    ".hero-tray .tray-more",
    ".control",
  ],
  "game/bound.css": [".bound-chains-lock"],
  "game/modifierList.css": [".modifier-list .modifier-list__chip"],
  "game/showcase/showcase.css": [".showcase-ordinal"],
  "game/craft/craft.css": [".craft-placed", ".craft-chosen", ".craft-stepper"],
  "game/deckbuilder/deckbuilder.css": [".deckbuilder.app-shell .db-filter-toggle"],
  "game/prompt.css": [".prompt-count", ".prompt > .prompt-streak", ".prompt > .prompt-sequence-clock", ".prompt > .prompt-budget"],
  "game/cardBarButton.css": [".card-bar-button__meta"],
  "game/market.css": [".market-purse", ".market-price", ".marketplace-left"],
  "game/overflow.css": [".pile-notice-tag", ".pile > .pile-fatigue"],
  "shop/shop.css": [".shop-wallet"],
  "shop/cosmetics-tokens.css": [".token-held", ".cosmetic-packs-held"],
  "shop/pack-grid.css": [
    ".shop-tile__price",
    ".shop-tile__badge",
    ".shop-detail__total",
    ".shop-qty__step",
    ".shop-qty__quick",
  ],
  "packs/packs.css": [".packs-tray__entry", ".packs-tray__count"],
  "economy/economy.css": [".fill-bar__caption"],
  "economy/xp.css": [".xp-reveal__level", ".xp-reveal__quest-pay"],
  "collection/collection.css": [".tavern.app-shell .collection-list"],
  "collection/browse.css": [".collection-screen .collection-count", ".collection-screen .collection-set", ".collection-screen .collection-deck-tile__count"],
  "rank/ladderRow.css": [".ladder"],
  "routes/stats.css": [".stats-table", ".stats-grid-figures dd", ".stats-pager-page"],
  "cards/cards.css": [
    ":is(.cf, .field-badges) .keyword",
    ":is(.cf, .field-badges) .cf-kw-more",
    ":is(.cf, .field-badges) button.cf-kw-more",
  ],
  "cards/tallies.css": [".tally-badge"],
};

const BALANCED = [
  "h1", "h2", "h3", ".prompt-title", ".hero-inspect-title", ".toast__title", ".draw-toast__line", ".result-overlay__word",
];

const CARD_FACE = /\.cf(?![\w-])|\.cf-[\w-]/;

/** The card-face rules that set font-variant-numeric (sorted): those set before #2123, and the keyword chips' (#8029). */
const FACE_NUMERIC = [
  "cards/cards.css: .cf .cf-num",
  "cards/cards.css: .cf .cost-gem",
  "cards/cards.css: .cf .stat",
  "cards/cards.css: :is(.cf, .field-badges) .keyword, :is(.cf, .field-badges) .cf-kw-more",
  "cards/cards.css: :is(.cf, .field-badges) button.cf-kw-more",
  "cards/cardstate.css: .cf .cf-state-text",
];

/** #5013: the selectors each sheet sets in capitals; none gains one. */
const UPPERCASE: Readonly<Record<string, number>> = { "cards/cards.css": 6, "index.css": 11 };
/** #5013: the most selectors set in capitals, in all. */
const UPPERCASE_MAX = 20;
/** #5013: the one letter-spacing of index.css's small-caps labels. */
const CAPS_TRACKING = "var(--tracking-caps)";

/** #5013: the game's words set in the display face, by the sheet that sets them. */
const DISPLAY: Readonly<Record<string, readonly string[]>> = {
  "index.css": ["h1", "h2", "h3", ".prompt-title", ".hero-inspect-title"],
  "game/animations.css": [".result-overlay__word"],
  "game/showcase/showcase.css": [".showcase-ribbon", ".chaos-banner-title"],
  "fx/fx.css": [".fx-banner", ".fx-result::after", ".fx-chaos"],
  "cards/cards.css": [".cf .card-name", ".cf .card-text"],
};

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

  it("#5013 R8857001 the small-caps labels share index.css's one rule at one letter-spacing, and the rest are card faces", () => {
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
  // #6541: the card view's Voice menu, True Craft a Card's menus and code box, and the fields #5759 left out.
  "cards/inspect/inspect.css": [".voice-preview select"],
  "game/craft/craft.css": [".craft-editor select", ".craft-editor .craft-code-text"],
  "game/deckbuilder/workshop.css": [".ws-select", ".ws-import-input", ".ws-code-input"],
  "practice/practice.css": [".practice-select select"],
  "routes/lobby.css": [".lobby .lobby-select", ".tavern.play-screen .lobby-select"],
  "settings/changeEmail.css": [".settings-email__input"],
  "bots/bots.css": [".bots-field"],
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

/** #6541: `NO_ZOOM_FIELDS` is kept by hand, so every `.tsx` that draws a field is held to `FIELD_FILES`. */
const TEXT_INPUT_TYPES: ReadonlySet<string> = new Set(["text", "search", "email", "number", "password", "tel", "url"]);

function fieldLines(path: string, source: string): { line: number; tag: string }[] {
  const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest, false, ts.ScriptKind.TSX);
  const found: { line: number; tag: string }[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
      const tag = node.tagName.getText(file);
      let field = tag === "select" || tag === "textarea";
      if (tag === "input") {
        const attr = node.attributes.properties.find(
          (property): property is ts.JsxAttribute => ts.isJsxAttribute(property) && property.name.getText(file) === "type",
        );
        const init = attr?.initializer;
        const literal = init !== undefined && ts.isJsxExpression(init) ? init.expression : init;
        // No type is a text box, and so is a type read at run time, which could be any.
        field =
          literal !== undefined && (ts.isStringLiteral(literal) || ts.isNoSubstitutionTemplateLiteral(literal))
            ? TEXT_INPUT_TYPES.has(literal.text)
            : true;
      }
      if (field) found.push({ line: file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1, tag });
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

type FieldEntry = { sizedBy: readonly string[] } | { exempt: string };

const FORM_CARD = "`.form-card input` is `font: inherit` and no ancestor sets a size, so it takes the page's 16 px (index.css body)";
const WS_ALL = [".ws-select", ".ws-code-input"] as const;
const LOBBY_SELECTS = [".lobby .lobby-select", ".tavern.play-screen .lobby-select"] as const;

const FIELD_FILES: Readonly<Record<string, FieldEntry>> = {
  "audio/AudioControls.tsx": { sizedBy: [".audio-controls__row select"] },
  "auth/CodeField.tsx": { exempt: "`.code-field__input` is 16 px at its base (auth/code-field.css)" },
  "auth/ConsentFields.tsx": { exempt: "`.consent-birth select` is `var(--type-lg)` at its base (auth/consent.css)" },
  "auth/UsernameField.tsx": { exempt: FORM_CARD },
  "battlegrounds/AlmanacCards.tsx": { sizedBy: [".db-search"] },
  "battlegrounds/CustomLobby.tsx": { sizedBy: LOBBY_SELECTS },
  "battlegrounds/Statistics.tsx": { sizedBy: [".stats-select"] },
  "battlegrounds/TierTribeFilters.tsx": { sizedBy: [".stats-select"] },
  "bots/BotsPage.tsx": { sizedBy: [".bots-field"] },
  "cards/inspect/VoicePreview.tsx": { sizedBy: [".voice-preview select"] },
  "collection/CosmeticsFilters.tsx": { sizedBy: [".db-search", ".db-sort-select"] },
  "daily/DailyFields.tsx": { sizedBy: [".dialog.daily-dialog .lobby-select"] },
  "daily/NewDailyDialog.tsx": { sizedBy: [".dialog.daily-dialog .lobby-select"] },
  "dungeon/start/StartScreen.tsx": { sizedBy: [".dungeon-seed-input"] },
  "dungeon/stats/DungeonStats.tsx": { sizedBy: [".dungeon-stats .dungeon-stats__select"] },
  "game/FormatPicker.tsx": { sizedBy: [".lean-newest__input"] },
  "game/LeanNewest.tsx": { sizedBy: [".lean-newest__input"] },
  "game/Prompt.tsx": { exempt: "`.prompt-x-input` is --type-xl at its base (game/prompt.css)" },
  "game/craft/CraftEditor.tsx": { sizedBy: [".craft-editor select", ".craft-editor .craft-code-text"] },
  "game/deckbuilder/DeckCosmeticsPicker.tsx": { sizedBy: [".ws-select"] },
  "game/deckbuilder/DeckEditor.tsx": { sizedBy: WS_ALL },
  "game/deckbuilder/FilterBar.tsx": { sizedBy: [".db-search", ".db-sort-select"] },
  "game/deckbuilder/ImportPanel.tsx": { sizedBy: [".ws-import-input"] },
  "game/deckbuilder/TrioEditor.tsx": { sizedBy: WS_ALL },
  "game/deckbuilder/TrioImportPanel.tsx": { sizedBy: [".ws-import-input"] },
  "lobby/LobbyScreen.tsx": { sizedBy: [...LOBBY_SELECTS, ".lobby-join-card .lobby-select"] },
  "lobby/shared.tsx": { sizedBy: [".lobby-panel__row input"] },
  "patches/PatchNotes.tsx": { exempt: "`.tavern.app-shell .patch-filter input` is --type-lg at its base (patches/patches.css)" },
  "practice/PracticeSetup.tsx": { sizedBy: [".practice-select select"] },
  "practice/SandboxPanel.tsx": { sizedBy: [".sandbox-panel__input", ".sandbox-panel__select", ".sandbox-panel__number"] },
  "replay/ShareGif.tsx": { sizedBy: [".replay-gif-panel select"] },
  "routes/CommandMenu.tsx": { exempt: "only Ctrl/Cmd+K opens the command menu, so no touch screen focuses it (R2118000)" },
  "routes/DevTools.tsx": { exempt: "a dev-only route" },
  "routes/QueuePanel.tsx": { sizedBy: LOBBY_SELECTS },
  "routes/account.tsx": { exempt: FORM_CARD },
  "routes/dev/fx.tsx": { exempt: "a dev-only route" },
  "routes/dev/puzzle.tsx": { exempt: "a dev-only route" },
  "routes/login.tsx": { exempt: FORM_CARD },
  "routes/reset-password.tsx": { exempt: FORM_CARD },
  "routes/stats.tsx": { sizedBy: [".stats-search-input", ".stats-select"] },
  "settings/ChangeEmail.tsx": { sizedBy: [".settings-email__input"] },
  "settings/controls.tsx": { sizedBy: [".settings-select"] },
  "shop/CosmeticPacks.tsx": { sizedBy: [".chase-tile__cards select"] },
  "stats/PatchSearch.tsx": { sizedBy: [".stats-search-input"] },
  "together/ChallengeDialog.tsx": { sizedBy: [".dialog.together-dialog .lobby-select"] },
  "together/ChallengeToast.tsx": { sizedBy: [".challenge-toast__pick .lobby-select"] },
  "together/ChatPanel.tsx": { sizedBy: [".chat-panel__compose input", ".chat-message__report select"] },
  "together/FriendList.tsx": { sizedBy: [".together-field"] },
  "together/FriendRows.tsx": { sizedBy: [".together-field"] },
};

function fieldSources(): Map<string, { line: number; tag: string }[]> {
  const out = new Map<string, { line: number; tag: string }[]>();
  for (const path of files(SRC, ".tsx")) {
    if (path.endsWith(".test.tsx")) continue;
    const found = fieldLines(path, readFileSync(path, "utf8"));
    if (found.length > 0) out.set(relative(SRC, path).replaceAll("\\", "/"), found);
  }
  return out;
}

describe("#6541 every field a screen draws is sized for a touch screen or exempted with its reason", () => {
  it("#6541 a file that draws a field is in FIELD_FILES", () => {
    const missing = [...fieldSources()]
      .filter(([file]) => FIELD_FILES[file] === undefined)
      .flatMap(([file, found]) => found.map(({ line, tag }) => `${file}:${line} <${tag}>`));
    expect(missing, "size the field under (pointer: coarse), list it in NO_ZOOM_FIELDS, and add its file to FIELD_FILES").toEqual([]);
  });

  it("#6541 a FIELD_FILES entry names a file that draws a field", () => {
    const drawing = fieldSources();
    expect(Object.keys(FIELD_FILES).filter((file) => !drawing.has(file))).toEqual([]);
  });

  it("#6541 every selector FIELD_FILES names is one NO_ZOOM_FIELDS checks, and every exemption has its reason", () => {
    const sized = new Set(Object.values(NO_ZOOM_FIELDS).flat());
    for (const [file, entry] of Object.entries(FIELD_FILES)) {
      if ("exempt" in entry) {
        expect(entry.exempt.length, file).toBeGreaterThan(10);
      } else {
        expect(entry.sizedBy.length, file).toBeGreaterThan(0);
        for (const selector of entry.sizedBy) expect(sized.has(selector), `${file}: ${selector}`).toBe(true);
      }
    }
  });

  it("#6541 the scan names a bare select by its file and line, and passes over a checkbox", () => {
    const source = [
      "export function Menu() {",
      "  return (",
      "    <div>",
      '      <input type="checkbox" />',
      '      <input type="range" />',
      "      <select>",
      "        <option />",
      "      </select>",
      '      <input type="search" />',
      "      <input />",
      "      <textarea />",
      "    </div>",
      "  );",
      "}",
    ].join("\n");
    expect(fieldLines("Menu.tsx", source)).toEqual([
      { line: 6, tag: "select" },
      { line: 9, tag: "input" },
      { line: 10, tag: "input" },
      { line: 11, tag: "textarea" },
    ]);
  });
});
