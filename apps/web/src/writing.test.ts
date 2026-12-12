// Checks apps/web/WRITING.md's machine-checkable rules. A player's sentence is a string
// or JSX text in a non-test source that zh-CN.json translates.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";
import { beforeAll, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { assaultContent } from "./wasm/index.ts";
import glossary from "../../../crates/shared/data/glossary.json";
import zhCN from "./i18n/zh-CN.json";

const SRC = dirname(fileURLToPath(import.meta.url));

/**
 * `text` with each `{placeholder}` (no `}` inside counts) blanked, as `/\{[^}]+\}/g` with `" "` does
 * (#4009: the class rescans a brace run from every position).
 */
function stripPlaceholders(text: string): string {
  let out = "";
  let at = 0;
  for (;;) {
    const open = text.indexOf("{", at);
    if (open === -1) return out + text.slice(at);
    const close = text.indexOf("}", open + 1);
    if (close === -1) return out + text.slice(at);
    if (close === open + 1) {
      out += text.slice(at, open + 1);
      at = open + 1;
    } else {
      out += `${text.slice(at, open)} `;
      at = close + 1;
    }
  }
}

/**
 * `word` without its edge non-alphanumerics, as `/^[^a-zA-Z0-9]+|[^a-zA-Z0-9]+$/g` cuts them (#4009:
 * the edge classes rescan from every position).
 */
function trimWord(word: string): string {
  let start = 0;
  while (start < word.length && !/[a-zA-Z0-9]/.test(word.charAt(start))) start++;
  let end = word.length;
  while (end > start && !/[a-zA-Z0-9]/.test(word.charAt(end - 1))) end--;
  return word.slice(start, end);
}

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    // ts-rs's generated wire types hold registry literals verbatim (the card's own straight
    // quotes in `"Miss" Mrow`'s full arts), not developer-written player prose: not walked,
    // as `i18n.test.ts`'s `sources()` already holds.
    if (statSync(path).isDirectory()) return name === "test" || relative(SRC, path) === join("wire", "generated") ? [] : sources(path);
    return /\.(ts|tsx)$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

/** The literals in `path` a player reads, the ones `zh-CN.json` has an entry for, each with its `file:line`. */
function wordsIn(path: string): { at: string; text: string }[] {
  const text = readFileSync(path, "utf8");
  // Neither doc comments (the walk never enters one) nor parent pointers (it goes down only, and `getStart` is
  // handed the file), as `i18n.test.ts` parses, and a literal's line is found only once it is kept: the same
  // words in less time (#5280's CI timed this file's setup out at 10 s on a loaded runner).
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: { at: string; text: string }[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) return;
    if (
      (ts.isStringLiteral(node) ||
        ts.isNoSubstitutionTemplateLiteral(node) ||
        ts.isTemplateHead(node) ||
        ts.isTemplateMiddle(node) ||
        ts.isTemplateTail(node) ||
        ts.isJsxText(node)) &&
      (Object.hasOwn(zhCN, node.text) || Object.hasOwn(zhCN, node.text.trim()))
    ) {
      const line = file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1;
      out.push({ at: `${relative(SRC, path)}:${String(line)}`, text: node.text });
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return out;
}

/** A developer word and the pattern that flags it, as WRITING.md's Plain table names it. */
const JARGON: readonly { word: string; pattern: RegExp }[] = [
  { word: "standard error", pattern: /\bstandard errors?\b/i },
  { word: "sample", pattern: /\bsamples?\b/i },
  { word: "artifact", pattern: /\bartifacts?\b/i },
  { word: "Δ", pattern: /Δ/u },
  { word: "Elo", pattern: /\bElo\b/ },
  { word: "drill-down", pattern: /\bdrill-down\b/i },
  { word: "SFX", pattern: /\bSFX\b/ },
  { word: "a rule's or section's number", pattern: /\bRule [A-Z]\d|§/u },
  { word: "Failed to", pattern: /^Failed to\b/ },
];

const MARKS: readonly { word: string; pattern: RegExp }[] = [
  { word: "a curly apostrophe", pattern: /’/u },
  { word: "a straight double quote", pattern: /"/u },
];

/** WRITING.md, Consistent: American spelling (#2445). "optimism" and "optimistic" are American too. */
const BRITISH =
  /colour|behaviour|centre|honour|favour|armour|licence|defence|catalogue|labell(ed|ing)|cancell(ed|ing)|modell(ed|ing)|travell(ed|ing)|(serial|normal|recogn|optim|organ)is[eai]/i;

let cachedTexts: { at: string; text: string }[] | undefined;

/** Parsing every source is the slow part, so the file's tests share one pass. */
function playerTexts(): { at: string; text: string }[] {
  cachedTexts ??= sources(SRC).flatMap(wordsIn);
  return cachedTexts;
}

function jargonIn(text: string): string[] {
  return JARGON.filter(({ pattern }) => pattern.test(text)).map(({ word }) => word);
}

function marksIn(text: string): string[] {
  return MARKS.filter(({ pattern }) => pattern.test(text)).map(({ word }) => word);
}

describe("WRITING.md the client's words for players", () => {
  // The one pass over every source is setup, not an assertion: it runs here, once, so a loaded runner
  // does not spend the first test's own budget on it.
  beforeAll(() => {
    playerTexts();
  });

  it("no sentence the client shows a player uses a developer word", () => {
    const texts = playerTexts();
    expect(texts.length).toBeGreaterThan(1000);
    const found = texts
      .flatMap(({ at, text }) => jargonIn(text).map((word) => `${at}: ${word}: ${JSON.stringify(text)}`))
      .sort();
    expect(found).toEqual([]);
  });

  it("no sentence the client shows a player has a curly apostrophe or a straight double quote, and no dictionary key a curly apostrophe", () => {
    const texts = playerTexts();
    const found = texts
      .flatMap(({ at, text }) => marksIn(text).map((word) => `${at}: ${word}: ${JSON.stringify(text)}`))
      .sort();
    expect(found).toEqual([]);
    expect(Object.keys(zhCN).filter((key) => key.includes("’"))).toEqual([]);
  });

  it("no sentence the client shows a player and no dictionary key spells a word the British way", () => {
    const found = playerTexts()
      .filter(({ text }) => BRITISH.test(text))
      .map(({ at, text }) => `${at}: ${JSON.stringify(text)}`)
      .sort();
    expect(found).toEqual([]);
    expect(Object.keys(zhCN).filter((key) => BRITISH.test(key))).toEqual([]);
    expect(BRITISH.test("Room cancelled. Its code no longer works.")).toBe(true);
    expect(BRITISH.test("Favourite card")).toBe(true);
    expect(BRITISH.test("Room canceled. Its code no longer works.")).toBe(false);
    expect(BRITISH.test("Read that edge as optimistic.")).toBe(false);
  });

  it("the guards flag the old words and marks and pass the new ones", () => {
    expect(jargonIn("No card is {z} standard errors from 50% yet.")).toHaveLength(1);
    expect(jargonIn("Sample size threshold:")).toHaveLength(1);
    expect(jargonIn("Played Δ")).toHaveLength(1);
    expect(jargonIn("Three decks with no cards in common make a trio for Conquest (Rule L4). Each card can appear in only one deck.")).toHaveLength(
      1,
    );
    expect(jargonIn("Failed to load card statistics.")).toHaveLength(1);
    expect(jargonIn("SFX volume")).toHaveLength(1);
    expect(jargonIn("Player stats are public by default. Elo ratings and rankings are kept separate.")).toHaveLength(1);
    expect(jargonIn("Loading drill-down data…")).toHaveLength(1);
    expect(jargonIn("No card is {z} margins or more from 50% yet.")).toEqual([]);
    expect(jargonIn("Too few games:")).toEqual([]);
    expect(jargonIn("Played vs held")).toEqual([]);
    expect(jargonIn("Three decks with no card in common make a trio for Conquest: each card can be in only one of them.")).toEqual([]);
    expect(jargonIn("The card statistics didn't load.")).toEqual([]);
    expect(jargonIn("Sound effects volume")).toEqual([]);
    expect(jargonIn("Player stats are public by default. Ratings and ranks are not shown here.")).toEqual([]);
    expect(jargonIn("Loading this card's details…")).toEqual([]);
    expect(marksIn("That page doesn’t exist.")).toHaveLength(1);
    expect(marksIn('"not enough games"')).toHaveLength(1);
    expect(marksIn("That page doesn't exist.")).toEqual([]);
    expect(marksIn("“not enough games”")).toEqual([]);
  });

  it("R3230000 no label has a capital past its first word outside the allowlist", () => {
    const hits: { key: string; flagged: string[] }[] = [];
    for (const key of Object.keys(zhCN)) {
      const words = stripPlaceholders(key).trim().split(/\s+/).filter(Boolean);
      if (words.length >= 2 && words.length <= 6 && !/[.?!]/.test(key) && !key.includes("\n")) {
        const flagged = strayCapitals(key);
        if (flagged.length > 0) {
          hits.push({ key, flagged });
        }
      }
    }
    expect(hits).toEqual([]);
  });

  it("R3230000 the guard flags Title Case and passes sentence case", () => {
    expect(strayCapitals("Dungeon Run")).toEqual(["Run"]);
    expect(strayCapitals("Most Toppled")).toEqual(["Toppled"]);
    expect(strayCapitals("Dungeon run")).toEqual([]);
    expect(strayCapitals("Back to Play together")).toEqual([]);
    expect(strayCapitals("Gain Armor")).toEqual([]);
    expect(strayCapitals("Choose Tributes")).toEqual([]);
    expect(strayCapitals("Field Spells and Traps")).toEqual([]);
    expect(strayCapitals(CATALOG["c002_speciesist"]?.name ?? "Speciesist")).toEqual([]);
  });

  it("R3230000 no key and no translation starts or ends with an arrow", () => {
    expect(ARROW.test("← Back")).toBe(true);
    expect(ARROW.test("Next patch →")).toBe(true);
    expect(ARROW.test("Back")).toBe(false);
    expect(ARROW.test("Next patch")).toBe(false);

    const failures: string[] = [];
    for (const [k, v] of Object.entries(zhCN)) {
      if (ARROW.test(k.trim())) failures.push(`key: ${k}`);
      if (typeof v === "string") {
        if (ARROW.test(v.trim())) failures.push(`val: ${v}`);
      } else if (v && typeof v === "object") {
        for (const [subk, subv] of Object.entries(v as Record<string, string>)) {
          if (typeof subv === "string" && ARROW.test(subv.trim())) {
            failures.push(`plural ${k}.${subk}: ${subv}`);
          }
        }
      }
    }
    expect(failures).toEqual([]);
  });

  it("R3230000 the words the issue retired are gone", () => {
    const retired = [
      "Dungeon Run",
      "Privacy Policy",
      "All Random",
      "Most Toppled",
      "Never Tried It",
      "Field Guide",
      "Field Spells and Traps",
      "Keep playing",
      "Leave game",
      "Leave fight",
      "Create an account",
      "Card almanac",
      "Privacy",
      "Terms",
      "← Back",
      "← Play together",
      "← All decks",
      "Back to lobby",
    ];
    for (const word of retired) {
      expect(Object.hasOwn(zhCN, word), `retired word still present: ${word}`).toBe(false);
    }
    expect(Object.hasOwn(zhCN, "Back")).toBe(true);
  });
});

const cardNames = Object.values(CATALOG).map((c) => c.name);
// #4115: proper names the client shows that are no catalog card — Heroic Power's powers, Profe
// Yates's old-replay choices, and the Anomaly boards. Each is removed whole, like "Play together",
// so its ordinary words stay flagged in any other label.
const PROPER_NAMES = [
  "Expedition Map",
  "Life Tap",
  "Steady Shot",
  "Cat Cafe",
  "Witness Value",
  "Armor Up",
  "Die Insect",
  "KY Brainstorm",
  "Terminus Tricks",
  "End Times",
  "Tank Up",
  "Wolf's Maw",
  "Iron Mandate",
  "Wrecked Spice Platform",
  "Drone Hideouts",
  "Frontier Outpost",
  // A set name that prompt keys carry ("Discover an Infinite Assault card").
  "Infinite Assault",
  // Stinkyscape's tribe, in "Discover an Automa Unit".
  "Automa Unit",
  // The Infinite Assault's upgrades, by the names players see (docs/infinite-assault.md IA3).
  "Expanded Context",
  "Bigger Dataset",
  "Fine-Tuned",
  "Reinforced Weights",
  "Raised Ceiling",
  "Hardened Shell",
  "Parallel Inference",
];
// The Infinite Assault's enemies and Commanders, by the names its day screen and briefing show
// (`crates/run/src/assault.json`, read through the module).
const ASSAULT_NAMES = ((content) => [
  ...content.doctrines.flatMap((doctrine) => doctrine.enemies),
  ...content.commanders.map((commander) => commander.name),
])(assaultContent());
const PHRASES_TO_REMOVE = [...cardNames, "Play together", ...PROPER_NAMES, ...ASSAULT_NAMES].sort((a, b) => b.length - a.length);

const cardTypes = Object.values(CATALOG).flatMap((c) => (c.type ? c.type.split(/\s+/) : []));
const cardTags = Object.values(CATALOG).flatMap((c) => (c.tags ?? []).flatMap((t) => t.split(/\s+/)));
const glossaryWords = glossary.entries.flatMap((e) =>
  [e.id, e.label, ...(e.aliases ?? [])].flatMap((s) => s.split(/\s+/)),
);

const EXPLICIT_NAMES =
  "JackiOh Jlore Credits Tickets Coins Embers Conquest Attack Defense Position Health Deck Decks Collection Almanac Practice Trios Backrow Legendary Mythic Rare Epic Shard Chase Classic Meditative Stinkyscape Core Prime Training Grounds Vanguard Universe Rift Trade Tributed Greed Opponent Cost Roblox GitHub Chrome Google Authenticator Authy English Chinese Latin Assault".split(
    /\s+/,
  );

const ALLOWED_WORDS = new Set<string>([
  ...cardTypes,
  ...cardTags,
  ...glossaryWords,
  ...EXPLICIT_NAMES,
]);

export function strayCapitals(text: string): string[] {
  let stripped = stripPlaceholders(text);

  for (const phrase of PHRASES_TO_REMOVE) {
    if (stripped.includes(phrase)) {
      stripped = stripped.replaceAll(phrase, " ");
    }
  }

  const clauses = stripped.split(/[.?!:;—–·(),“”]\s*|\s-\s/).map((c) => c.trim()).filter(Boolean);

  const flagged: string[] = [];
  for (const clause of clauses) {
    const words = clause.split(/\s+/).filter(Boolean);
    const laterWords = words.slice(1);
    for (const raw of laterWords) {
      const subwords = raw.split("-");
      for (const sub of subwords) {
        const word = trimWord(sub);
        if (!word || !/^[A-Z]/.test(word)) continue;
        if (/^[A-Z0-9+/]+$/.test(word)) continue;
        if (word.length === 1) continue;

        const noApostropheS = word.endsWith("'s") ? word.slice(0, -2) : word;
        const noS = noApostropheS.endsWith("s") ? noApostropheS.slice(0, -1) : noApostropheS;
        const noEs = noApostropheS.endsWith("es") ? noApostropheS.slice(0, -2) : noApostropheS;

        if (
          ALLOWED_WORDS.has(word) ||
          ALLOWED_WORDS.has(noApostropheS) ||
          ALLOWED_WORDS.has(noS) ||
          ALLOWED_WORDS.has(noEs)
        ) {
          continue;
        }

        flagged.push(word);
      }
    }
  }

  return flagged;
}

const ARROW = /^[←→↑↓]|[←→↑↓]$/u;

/**
 * WRITING.md, Consistent: a count that can be 1 reads in the singular ("1 game", not "1 games").
 * The scan walks every `t()` call the way `i18n.test.ts`'s amount scan does and flags each literal
 * key that puts a plural noun right after a `{token}`. A noun counts when the client also writes
 * its singular after a placeholder or a number somewhere (`{x} game`, `1 game`), plus the seeds
 * below, so a verb after a name (`{name} invites`) never trips it. A flagged call passes when it
 * sits in a branch of a conditional that compares with 1 (the `=== 1 ? … : …` shape every fix
 * used), or when its own file also holds the singular key; otherwise its key needs a `NEVER_ONE`
 * row saying why its number is never 1.
 */

/**
 * Singulars the scan counts even where no singular stands after a number: the fixes already on
 * main attest theirs today, but a revert would take the attestation with it, and the scan must
 * still flag the bare plural (as the DayScreen probe below holds).
 */
const SINGULAR_SEEDS = ["game", "attempt", "boost", "copy", "line", "pt"];

/** Every lowercase word that stands after a `{token}` or a bare number in `keys`. */
function singularsIn(keys: readonly string[]): Set<string> {
  const found = new Set<string>();
  for (const key of keys) {
    const words = key.split(/\s+/);
    for (let index = 1; index < words.length; index++) {
      const before = words[index - 1] ?? "";
      // A placeholder it closes (`{name} invites`), or a bare number (`1 game`); a grouping
      // comma is no number (`lobby, invite` attests nothing), and grouped numbers (`1,200`)
      // never stand in a key.
      if (!before.endsWith("}") && !/^\d+$/.test(before)) continue;
      const word = trimWord(words[index] ?? "").toLowerCase();
      if (word.length > 0) found.add(word);
    }
  }
  return found;
}

/** `plural` without its plural ending ("games" to "game", "enemies" to "enemy"). */
function singularForms(plural: string): string[] {
  const word = plural.toLowerCase();
  const forms: string[] = [];
  if (word.endsWith("ies") && word.length > 4) forms.push(word.slice(0, -3) + "y");
  if (word.endsWith("s") && !word.endsWith("ss") && word.length > 2) forms.push(word.slice(0, -1));
  return forms;
}

/** Whether `condition` compares a side against the literal 1 (`=== 1`, `> 1`, `1 !== …`). */
function conditionComparesWithOne(condition: ts.Expression): boolean {
  const COMPARE = new Set([
    ts.SyntaxKind.EqualsEqualsEqualsToken,
    ts.SyntaxKind.EqualsEqualsToken,
    ts.SyntaxKind.ExclamationEqualsEqualsToken,
    ts.SyntaxKind.ExclamationEqualsToken,
    ts.SyntaxKind.LessThanToken,
    ts.SyntaxKind.LessThanEqualsToken,
    ts.SyntaxKind.GreaterThanToken,
    ts.SyntaxKind.GreaterThanEqualsToken,
  ]);
  let found = false;
  const visit = (node: ts.Node): void => {
    if (found) return;
    if (ts.isBinaryExpression(node) && COMPARE.has(node.operatorToken.kind)) {
      const one = (side: ts.Expression): boolean => ts.isNumericLiteral(side) && Number(side.text) === 1;
      if (one(node.left) || one(node.right)) {
        found = true;
        return;
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(condition);
  return found;
}

/** A `t()` literal with whether it sits in a branch of a conditional that compares with 1. */
type GuardedLiteral = { at: string; key: string; guarded: boolean };

/**
 * Each literal a `t()` call in `text` prints, with its `file:line`. A call whose first argument
 * is itself a conditional (or a `??`/`||` fallback) yields each branch's literals; a literal is
 * guarded when its branch, or any enclosing conditional holding the call in a branch, compares
 * with 1. Neither doc comments (the walk never enters one) nor parent pointers (it goes down
 * only, and `getStart` is handed the file).
 */
function tCallLiterals(path: string, text: string): GuardedLiteral[] {
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: GuardedLiteral[] = [];
  const branches = (node: ts.Expression, guarded: boolean): { node: ts.Expression; guarded: boolean }[] => {
    if (ts.isParenthesizedExpression(node)) return branches(node.expression, guarded);
    if (ts.isConditionalExpression(node)) {
      const holds = guarded || conditionComparesWithOne(node.condition);
      return [...branches(node.whenTrue, holds), ...branches(node.whenFalse, holds)];
    }
    if (
      ts.isBinaryExpression(node) &&
      (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken || node.operatorToken.kind === ts.SyntaxKind.BarBarToken)
    ) {
      return [...branches(node.left, guarded), ...branches(node.right, guarded)];
    }
    return [{ node, guarded }];
  };
  const visit = (node: ts.Node, stack: readonly ts.Node[]): void => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "t") {
      let guarded = false;
      for (let at = stack.length - 1; at >= 0 && !guarded; at--) {
        const holds = stack[at]!;
        const child = at + 1 < stack.length ? stack[at + 1]! : node;
        if (
          ts.isConditionalExpression(holds) &&
          (holds.whenTrue === child || holds.whenFalse === child) &&
          conditionComparesWithOne(holds.condition)
        ) {
          guarded = true;
        }
      }
      const first = node.arguments[0];
      for (const branch of first === undefined ? [] : branches(first, guarded)) {
        const literal = branch.node;
        if (!ts.isStringLiteral(literal) && !ts.isNoSubstitutionTemplateLiteral(literal)) continue;
        if (literal.text.length === 0) continue;
        const line = file.getLineAndCharacterOfPosition(literal.getStart(file)).line + 1;
        out.push({ at: `${relative(SRC, path)}:${String(line)}`, key: literal.text, guarded: branch.guarded });
      }
    }
    ts.forEachChild(node, (child) => visit(child, [...stack, node]));
  };
  visit(file, []);
  return out;
}

/** A flagged call: its `file:line`, its key, and the counted plural nouns no guard covers. */
type PluralFlag = { at: string; key: string; nouns: string[] };

/**
 * The flagged calls in `text`: each literal putting a counted plural noun right after a
 * `{token}` that is neither guarded by a comparison with 1 nor covered by its file's own
 * singular key.
 */
function pluralFlags(path: string, text: string, counted: ReadonlySet<string>): PluralFlag[] {
  const calls = tCallLiterals(path, text);
  const singulars = singularsIn(calls.map((call) => call.key));
  const pattern = /\{[^{}]*\}\s+([A-Za-z]+)/g;
  const flags: PluralFlag[] = [];
  for (const call of calls) {
    pattern.lastIndex = 0;
    let match: RegExpExecArray | null;
    const nouns: string[] = [];
    while ((match = pattern.exec(call.key)) !== null) {
      const forms = singularForms(match[1]!);
      if (forms.some((form) => counted.has(form))) nouns.push(match[1]!);
    }
    if (nouns.length === 0 || call.guarded) continue;
    if (nouns.every((noun) => singularForms(noun).some((form) => singulars.has(form)))) continue;
    flags.push({ at: call.at, key: call.key, nouns });
  }
  return flags.sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
}

/** A flag as the scan reports it: `file:line: "key" (plural "noun")`. */
function flagText(flag: PluralFlag): string {
  return `${flag.at}: ${JSON.stringify(flag.key)} (plural "${flag.nouns.join('", "')}")`;
}

/** The rows of `rows` matching no key of `keys`: the stale ones. */
function staleRows(rows: readonly { key: string }[], keys: ReadonlySet<string>): string[] {
  return rows.filter((row) => !keys.has(row.key)).map((row) => row.key);
}

/**
 * The flagged keys whose number is never 1, each with one line saying why. Where the noun
 * agrees with another number than the count (`1 of 30 cards`, `1/3 decks`), the reason names
 * that number instead.
 */
const NEVER_ONE: readonly { key: string; reason: string }[] = [
  { key: "A move every {min} to {max} days", reason: "the range's longest time per move is 14 days" },
  { key: "At least {floor} of your {size} cards come from {set}.", reason: "the floor is 15 cards of a 30-card deck" },
  { key: "Deck: {count} cards", reason: "a level's generated deck fills its 25+ rarity slots" },
  {
    key: "It goes on without you. Come back within {seconds} seconds or it counts as a loss.",
    reason: "the disconnect grace is 60 seconds",
  },
  { key: "Remove {count} cards", reason: "the campfire always removes 2 cards" },
  { key: "What you watch runs {seconds} seconds behind the game.", reason: "the spectate delay is 5 seconds" },
  { key: "Win with all {count} decks · game {game} of at most {max}", reason: "a series needs 3 deck wins" },
  {
    key: "You have {count} decks, the most you can keep. Delete one to duplicate this.",
    reason: "the saved-deck cap is 10 decks",
  },
  {
    key: "You have {count} decks, the most you can keep. Delete one to import this.",
    reason: "the saved-deck cap is 10 decks",
  },
  {
    key: "You have {count} decks, the most you can keep. Delete one to make room.",
    reason: "the saved-deck cap is 10 decks",
  },
  { key: "You won a game with each of your {count} decks.", reason: "a series needs 3 deck wins" },
  { key: "Your opponent won a game with each of their {count} decks.", reason: "a series needs 3 deck wins" },
  {
    key: "Your teammate plays on without you. After {seconds} seconds the AI plays your seat until you come back.",
    reason: "the disconnect grace is 60 seconds",
  },
  { key: "seen {n} of {m} cards", reason: "the noun agrees with {m}, the pool's card count" },
  { key: "{count} / {size} cards", reason: "the noun agrees with {size}, the deck's 30 cards" },
  { key: "{count} packs", reason: "the pity thresholds are 10, 20 and 30 packs" },
  { key: "{count}/{size} cards", reason: "the noun agrees with {size}, the deck's 30 cards" },
  { key: "{count}/{size} decks", reason: "the noun agrees with {size}, the trio's 3 slots" },
  { key: "{deck}, {count} of {size} cards, {status}, not saved yet", reason: "the noun agrees with {size}, the deck's 30 cards" },
  { key: "{deck}, {count} of {size} cards, {status}", reason: "the noun agrees with {size}, the deck's 30 cards" },
  {
    key: "{plays} of {needed} plays to the next level",
    reason: "the noun agrees with {needed}, the next level's plays, first at 3",
  },
  {
    key: "{price} Jlore · {slots} cards · one card is always {rarity} or better",
    reason: "a card pack holds 5 slots",
  },
  { key: "{slots} cards, at least one {floor} or better", reason: "a card pack holds 5 slots" },
  { key: "{slots} cosmetics · one is always {rarity} or better", reason: "a cosmetic pack holds 5 slots" },
  { key: "{tier} {division} · {pips}/{total} pips", reason: "the noun agrees with {total}, the division's 3 pips" },
  { key: "{trio}, {count} of {size} decks, {status}, not saved yet", reason: "the noun agrees with {size}, the trio's 3 slots" },
  { key: "{trio}, {count} of {size} decks, {status}", reason: "the noun agrees with {size}, the trio's 3 slots" },
];

let cachedFlags: PluralFlag[] | undefined;

/** Every flagged call in every non-test source, in one pass. */
function livePluralFlags(): PluralFlag[] {
  if (cachedFlags !== undefined) return cachedFlags;
  const calls = sources(SRC).flatMap((path) => {
    const text = readFileSync(path, "utf8");
    return text.includes("t(") ? tCallLiterals(path, text) : [];
  });
  const counted = new Set([...singularsIn(calls.map((call) => call.key)), ...SINGULAR_SEEDS]);
  cachedFlags = sources(SRC)
    .flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return text.includes("t(") ? pluralFlags(path, text, counted) : [];
    })
    .sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
  return cachedFlags;
}

describe("WRITING.md a count that can be 1 reads in the singular", () => {
  // The pass over every source is setup, not an assertion: it runs here, once, so a loaded
  // runner does not spend the first test's own budget on it.
  beforeAll(() => {
    livePluralFlags();
  });

  it("the scan flags a bare plural, names its file and line, and passes the fixed shapes", () => {
    const counted = new Set([...singularsIn(["{n} game", "{n} enemy"]), ...SINGULAR_SEEDS]);
    const probe = join(SRC, "probe.tsx");
    expect(pluralFlags(probe, 'const games = t("{n} games", { n });', counted).map(flagText)).toEqual([
      'probe.tsx:1: "{n} games" (plural "games")',
    ]);
    // A branch that compares with 1, either side of the call.
    expect(
      pluralFlags(probe, "const games = n === 1 ? t(`{n} game`, { n }) : t(`{n} games`, { n });", counted).map(flagText),
    ).toEqual([]);
    // The singular key in the same file covers the plural call.
    expect(
      pluralFlags(
        probe,
        ['const one = t("{n} game", { n });', 'const many = t("{n} games", { n });'].join("\n"),
        counted,
      ).map(flagText),
    ).toEqual([]);
    // A verb after a name is no plural: its singular stands nowhere.
    expect(pluralFlags(probe, 'const line = t("{name} invites you to a lobby");', counted).map(flagText)).toEqual([]);
    expect(
      pluralFlags(probe, 'const line = n === 1 ? t("{n} enemy", { n }) : t("{n} enemies", { n });', counted).map(flagText),
    ).toEqual([]);
    // A row matching nothing is stale.
    expect(staleRows([{ key: "{n} games" }], new Set(["{n} games"]))).toEqual([]);
    expect(staleRows([{ key: "{n} games" }], new Set(["{n} cards"]))).toEqual(["{n} games"]);
  });

  it("every flagged call has a NEVER_ONE row with a reason, and no row is stale", () => {
    const flags = livePluralFlags();
    const covered = new Set(NEVER_ONE.map((row) => row.key));
    expect(flags.filter((flag) => !covered.has(flag.key)).map(flagText)).toEqual([]);
    expect(NEVER_ONE.length).toBeGreaterThan(0);
    const keys = new Set(flags.map((flag) => flag.key));
    for (const row of NEVER_ONE) {
      expect(row.reason.trim().length, `NEVER_ONE row without a reason: ${row.key}`).toBeGreaterThan(0);
    }
    expect(staleRows(NEVER_ONE, keys)).toEqual([]);
  });
});
