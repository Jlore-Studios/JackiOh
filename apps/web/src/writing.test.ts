// Checks apps/web/WRITING.md's machine-checkable rules. A player's sentence is a string
// or JSX text in a non-test source that zh-CN.json translates.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";
import { beforeAll, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { bgContent } from "./battlegrounds/content.ts";
import { assaultContent } from "./wasm/index.ts";
import flavourTable from "../../../crates/cards/flavour.json";
import bgHallOfFame from "../../../crates/run/src/battlegrounds/puzzle/hall_of_fame.json";
import hallOfFame from "../../../crates/run/src/puzzle/hall_of_fame.json";
import glossary from "../../../crates/shared/data/glossary.json";
import zhCN from "./i18n/zh-CN.json";

const SRC = dirname(fileURLToPath(import.meta.url));

/** `text` with each `{placeholder}` blanked (#4009). */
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

/** `word` without its edge non-alphanumerics (#4009). */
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
    // ts-rs's generated wire types hold registry literals verbatim, not player prose.
    if (statSync(path).isDirectory()) return name === "test" || relative(SRC, path) === join("wire", "generated") ? [] : sources(path);
    return /\.(ts|tsx)$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

/** Each dictionary key's words before its first `{placeholder}`: how a template the client fills in begins. */
const KEY_HEADS = new Set(Object.keys(zhCN).flatMap((key) => (key.indexOf("{") > 0 ? [key.slice(0, key.indexOf("{"))] : [])));

type PlayerText = { at: string; text: string; /** The words before a template's first `${…}`, not a whole sentence. */ opening: boolean };

/** What holds a text. One look at each node's kind, not a guard called per kind: the walk is most of the pass (#9466). */
const TEXT_KINDS: ReadonlySet<ts.SyntaxKind> = new Set([
  ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.NoSubstitutionTemplateLiteral,
  ts.SyntaxKind.TemplateHead,
  ts.SyntaxKind.TemplateMiddle,
  ts.SyntaxKind.TemplateTail,
  ts.SyntaxKind.JsxText,
]);
const { ImportDeclaration, ExportDeclaration, TemplateHead } = ts.SyntaxKind;
const { forEachChild } = ts;

function wordsIn(path: string): PlayerText[] {
  const text = readFileSync(path, "utf8");
  // No doc comments or parent pointers, and a literal's line is found only once it is kept (#5280 timed out at 10 s).
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: PlayerText[] = [];
  const visit = (node: ts.Node): void => {
    const { kind } = node;
    if (kind === ImportDeclaration || kind === ExportDeclaration) return;
    if (!TEXT_KINDS.has(kind)) {
      forEachChild(node, visit);
      return;
    }
    const { text: words } = node as ts.LiteralLikeNode;
    const known = Object.hasOwn(zhCN, words) || Object.hasOwn(zhCN, words.trim());
    const opening = !known && kind === TemplateHead && KEY_HEADS.has(words);
    if (known || opening) {
      const line = file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1;
      out.push({ at: `${relative(SRC, path)}:${String(line)}`, text: words, opening });
    }
  };
  visit(file);
  return out;
}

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
  { word: "validate", pattern: /\bvalidat/i },
];

const MARKS: readonly { word: string; pattern: RegExp }[] = [
  { word: "a curly apostrophe", pattern: /’/u },
  { word: "a straight double quote", pattern: /"/u },
];

/** WRITING.md, Consistent: American spelling (#2445). "optimism" and "optimistic" are American too. */
const BRITISH =
  /colour|behaviour|centre|honour|favour|armour|licence|defence|catalogue|neighbour|rumour|apologis|sceptre|any more[.!?]|\btick(ed)? the box|labell(ed|ing)|cancell(ed|ing)|modell(ed|ing)|travell(ed|ing)|(serial|normal|recogn|optim|organ)is[eai]/i;

/**
 * BRITISH and the words only a card's flavour line has used (#8005). A flavour line is prose with no
 * name on the wire or in storage, so it needs no shipped spelling, which some client keys keep.
 */
const BRITISH_FLAVOUR = new RegExp(
  `${BRITISH.source}|flavours?\\b|travell(ed|ing|ers?)|\\bgrey`,
  "i",
);

/**
 * R8857000: WRITING.md's rules on how one thing is said, by the pattern that breaks each. Held over the
 * client's own sentences alone (`saidTexts`, a template's opening words included): the engine's, the server's and
 * the cards' are not reworded here.
 */
const SAID_ONE_WAY: readonly { rule: string; pattern: RegExp }[] = [
  {
    rule: "a contraction",
    pattern: /\b(could|did|does|do|is|was|were|are|has|have|had|will|would|should) not\b|\bcannot\b|\byou (are(?! here\b)|will)\b/i,
  },
  // "Unit zone" is a place on the board, which the cards print as "unit zone".
  { rule: "a game term's capital", pattern: /\b(units?(?! zones?\b)|spells?|traps?|tributes?|health)\b(?![^{]*\})/ },
  { rule: "a counter's capitals", pattern: /\b(Plague|Grade|Brittle|Burn|Toxic|Woozy) counters?\b/ },
  { rule: "tap or press, never click", pattern: /\bclick/i },
  { rule: "a space before a unit of time", pattern: /[\d}](s|m|min|h|d)\b/ },
  { rule: "the count first: {count} × {thing}", pattern: /\} × \{(count|stacks|n)\}/ },
  { rule: "… didn't load", pattern: /couldn't load|couldn't be loaded|^Reading / },
];

/** R8857000: a name that gave way to the one the page, the mode or the rules print. */
const OLD_NAMES: readonly { was: RegExp; now: string }[] = [
  { was: /\bPlay together\b/, now: "Friends" },
  { was: /\bvs AI\b/, now: "against the AI" },
  { was: /\b(room code|co-op room|'s room|(this|that) room)\b/i, now: "lobby" },
  { was: /\bHeld packs\b/i, now: "Unopened packs" },
  { was: /\bHP\b/, now: "Health" },
  { was: /\bRetry\b/, now: "Try again" },
  { was: /\bWin %/, now: "Win rate" },
  { was: /^(Exit|Exit \w+)$/, now: "Leave" },
  { was: /\bin (Almanac|Collection)\b/, now: "the Almanac, the Collection" },
  { was: /\b(run|player|full|extended|loading) stats\b/i, now: "statistics" },
];

/** A lowercase word alone ("units", "trap") is a machine's: a zone, a kind, a test id. */
const MACHINE_WORD = /^[a-z]+$/;

function saidWrong(text: string): string[] {
  if (MACHINE_WORD.test(text)) return [];
  return SAID_ONE_WAY.filter(({ pattern }) => pattern.test(text)).map(({ rule }) => rule);
}

function oldNamesIn(text: string): string[] {
  return OLD_NAMES.filter(({ was }) => was.test(text)).map(({ now }) => now);
}

let cachedTexts: PlayerText[] | undefined;

/** Parsing every source is the slow part, so the file's tests share one pass. */
function saidTexts(): PlayerText[] {
  cachedTexts ??= sources(SRC).flatMap(wordsIn);
  return cachedTexts;
}

function playerTexts(): PlayerText[] {
  return saidTexts().filter(({ opening }) => !opening);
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

  it("no card's flavour line spells a word the British way (#8005)", () => {
    const found = Object.entries(flavourTable)
      .flatMap(([id, entry]) => {
        const line = typeof entry === "object" && "flavour" in entry ? entry.flavour : undefined;
        return typeof line === "string" && BRITISH_FLAVOUR.test(line) ? [`${id}: ${JSON.stringify(line)}`] : [];
      })
      .sort();
    expect(found).toEqual([]);
    expect(BRITISH_FLAVOUR.test("Bot lane, where the carries live and the supports apologise.")).toBe(true);
    expect(BRITISH_FLAVOUR.test("A little spore of encouragement for the neighbours.")).toBe(true);
    expect(BRITISH_FLAVOUR.test("Small, grey, and rather pleased with the whole thing.")).toBe(true);
    expect(BRITISH_FLAVOUR.test("Pre-worn, well travelled and smelling faintly of victory.")).toBe(true);
    expect(BRITISH_FLAVOUR.test("Bot lane, where the carries live and the supports apologize.")).toBe(false);
    expect(BRITISH_FLAVOUR.test("Small, gray, and rather pleased with the whole thing.")).toBe(false);
    expect(BRITISH_FLAVOUR.test("Something under the river has been waiting all match to stretch.")).toBe(false);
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

  it("R8857000 the client says one thing one way: contractions, the game's capitals, tap and press, times, counts and failed loads", () => {
    const found = saidTexts()
      // The cards' own words, which `modeText.ts` holds, are the catalog's.
      .filter(({ at }) => !at.startsWith("game/modeText.ts:"))
      .flatMap(({ at, text }) => saidWrong(text).map((rule) => `${at}: ${rule}: ${JSON.stringify(text)}`))
      .sort();
    expect(found).toEqual([]);
  });

  it("R8857000 no sentence the client shows a player uses a name the site has retired", () => {
    const found = saidTexts()
      .flatMap(({ at, text }) => oldNamesIn(text).map((now) => `${at}: say ${now}: ${JSON.stringify(text)}`))
      .sort();
    expect(found).toEqual([]);
  });

  it("R8857000 the page drawn before the client loads (index.html) says it the same way", () => {
    const html = readFileSync(join(SRC, "..", "index.html"), "utf8");
    const page = new DOMParser().parseFromString(html, "text/html");
    for (const element of page.querySelectorAll("script, style")) element.remove();
    const texts = [...page.querySelectorAll("*")]
      .flatMap((element) => [...element.childNodes])
      .filter((node) => node.nodeType === Node.TEXT_NODE)
      .flatMap((node) => (node.textContent ?? "").trim() || []);
    const described = [...page.querySelectorAll("meta[content]")].map((meta) => meta.getAttribute("content") ?? "").filter((text) => text.includes(". "));
    expect(texts).toContain("Play");
    expect(described.length).toBeGreaterThan(0);
    expect([...texts, ...described].filter((text) => saidWrong(text).length + oldNamesIn(text).length > 0)).toEqual([]);
  });

  it("R8857000 the guards flag the old ways and names and pass the new ones", () => {
    const wrong = [
      "This device could not keep your run.",
      "You are reconnecting",
      "Your enemy units",
      "Plague counters",
      "+{more} more · click to see them all",
      "{days}d {hours}h left",
      "{item} × {count}",
      "Your collection couldn't be loaded.",
    ];
    for (const text of wrong) expect(saidWrong(text), text).not.toEqual([]);
    const right = [
      "You are here",
      "This {type} stands in a unit zone",
      "{health} Health",
      "Plague Counters",
      "{days} d {hours} h left",
      "{count} × {item}",
      "Your collection didn't load.",
    ];
    for (const text of right) expect(saidWrong(text), text).toEqual([]);
    expect(oldNamesIn("Back to Play together")).toEqual(["Friends"]);
    expect(oldNamesIn("Dungeon run stats")).toEqual(["statistics"]);
    expect(oldNamesIn("Radiant stats")).toEqual([]);
    expect(oldNamesIn("Collection")).toEqual([]);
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
    expect(strayCapitals("Back to Friends")).toEqual([]);
    expect(strayCapitals("Back to Play")).toEqual([]);
    expect(strayCapitals("Quick Play")).toEqual(["Play"]);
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

  it("R9058000 no dictionary key calls the Play menu the lobby", () => {
    for (const key of ["Back to the lobby", "{reason}. Head back to the lobby."]) {
      expect(Object.hasOwn(zhCN, key), `retired words still present: ${key}`).toBe(false);
    }
    expect(Object.hasOwn(zhCN, "Back to Play")).toBe(true);
    expect(Object.hasOwn(zhCN, "{reason}. Head back to Play.")).toBe(true);
  });
});

const cardNames = Object.values(CATALOG).map((c) => c.name);
// #4115: proper names that are no catalog card, each removed whole so its ordinary words stay flagged elsewhere.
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
  // The puzzles' own set (R8363000), by the name its cards print.
  "Puzzle Box",
  // The eight-player mode and its set (R9249052).
  "Battlegrounds",
  // The mode whose decks are bought during the game, and its set (§19).
  "Jlore Jlards",
  // The puzzles' timed mode (§17.11), by its name, which a server refusal writes mid-sentence.
  "Puzzle Rush",
  // The single-player mode's name (#8350, R8350000), as the Play hub's card and the command menu write it.
  "The Tower",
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
  // Core #65's name before #5865 (R5865030), which its prompt titles keep on the catalogs the build carries.
  "Masochism Mask",
  // The players' bots' own ladder (SPEC §9.14, R7863000), as /arena and the bots page name it.
  "Bot Arena",
  // VG #190 Deal with the Devil's deals.
  "Metal Flesh",
  "Midas's Touch",
  "Crowdsourced Help",
  "Payday Loan",
  // The Heroic cards' options (R5865020), as their text prints them and their choice cards name them (#8460).
  "Captain of the Guard",
  "Merciless Pursuit",
  "Blast Tremor",
  "Melodious Tune",
  "Power Ballad",
  "Devastation Flail",
  "Verdant Aria",
  "Starlight Sonata",
  "Iron Requiem",
  "Static Lullaby",
  "Arcane Passage",
  "Principal Arcanum",
  "Imperial Sigil",
  "Bright Bulwark",
  "Light Ribbons",
  "Shadow Tendrils",
  "Royal Amnesty",
  "Wicked Escapade",
  "Mercy Is Not Forgiveness",
  "Caressing Moonlight",
  "Twilight Trill",
  "Gentle but Cruel",
  // The Puzzle Hall of Fame's first card back (R8366003).
  "Proof by Construction",
  // The Vainglorious Quests' stages that no card is named after (VG #96, VG #200), as the inspect panel names them (R9022000).
  "The First Trial",
  "The Second Trial",
  "The Last Trial",
  // The Coin, by its short name on VG+ #21 Go Big or Go Home's first prize.
  "a Coin",
  // VG+ #14 J-lease V-Vain EX-plorer's crafted Field Spells and their effects (R9663071), as its choices name them.
  "The River",
  "Base Walls",
  "The Fountain",
  "Bursting Geyser",
  "Lava Stream",
  "Nesting Grounds",
  "Radiant Crystals",
  "Runic Inscriptions",
  "Shining Moonlight",
  "Snapping Plants",
  "Edge of the World",
  "Unending Stampede",
  "Treasure Trove",
  "Mysterious Portal",
  "Arcane Dust",
  // R10041002: the character of "BOOM! Big Max", whose emote is named after them.
  "Big Max",
];
const ASSAULT_NAMES = ((content) => [
  ...content.doctrines.flatMap((doctrine) => doctrine.enemies),
  ...content.commanders.map((commander) => commander.name),
])(assaultContent());
/** Battlegrounds' hero powers and augments (#9260), names like a card's. */
const BATTLEGROUNDS_NAMES = (({ heroes, augments }) => [
  ...Object.values(heroes).map((hero) => hero.power.name),
  ...Object.values(augments).map((augment) => augment.name),
])(bgContent());
/** The titles of both Halls of Fame's puzzles (R8365002, R9975000), names like a card's. */
const PUZZLE_TITLES = [...(hallOfFame as { title: string }[]), ...(bgHallOfFame as { title: string }[])].map(({ title }) => title);

// "Back to Play" is removed whole (R9058000): it names the page Play, and any other "Play" stays flagged.
const PHRASES_TO_REMOVE = [...cardNames, "Back to Play", "Friends", "Shop", ...PROPER_NAMES, ...ASSAULT_NAMES, ...BATTLEGROUNDS_NAMES, ...PUZZLE_TITLES].sort((a, b) => b.length - a.length);

const cardTypes = Object.values(CATALOG).flatMap((c) => (c.type ? c.type.split(/\s+/) : []));
const cardTags = Object.values(CATALOG).flatMap((c) => (c.tags ?? []).flatMap((t) => t.split(/\s+/)));
const glossaryWords = glossary.entries.flatMap((e) =>
  [e.id, e.label, ...(e.aliases ?? [])].flatMap((s) => s.split(/\s+/)),
);

const EXPLICIT_NAMES =
  "JackiOh Jlore Studios Credits Tickets Coins Embers Conquest Attack Defense Position Health Deck Decks Collection Almanac Practice Trios Backrow Legendary Mythic Rare Epic Shard Chase Classic Meditative Stinkyscape Vainglorious Core Prime Training Grounds Vanguard Universe Rift Trade Tributed Greed Opponent Cost Roblox GitHub Chrome Google Authenticator Authy Scout English Chinese Latin Assault Barleymow".split(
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
 * WRITING.md, Consistent: a count that can be 1 reads in the singular ("1 game", not "1 games"). The scan flags each `t()` literal key putting a
 * plural noun right after a `{token}` when the client also writes its singular after a placeholder or a number (plus the seeds below), so a verb
 * after a name (`{name} invites`) never trips it. A flagged call passes in a branch of a conditional comparing with 1, or when its own file holds
 * the singular key; otherwise its key needs a `NEVER_ONE` row saying why its number is never 1.
 */

/** Singulars the scan counts even where no singular stands after a number: a revert of the fixes would take their attestation, and the bare plural must still be flagged (as the DayScreen probe below holds). */
const SINGULAR_SEEDS = ["game", "attempt", "boost", "copy", "line", "pt"];

function singularsIn(keys: readonly string[]): Set<string> {
  const found = new Set<string>();
  for (const key of keys) {
    const words = key.split(/\s+/);
    for (let index = 1; index < words.length; index++) {
      const before = words[index - 1] ?? "";
      // A placeholder it closes, or a bare number (`1 game`); a grouping comma is no number (`lobby, invite`), and grouped numbers never stand in a key.
      if (!before.endsWith("}") && !/^\d+$/.test(before)) continue;
      const word = trimWord(words[index] ?? "").toLowerCase();
      if (word.length > 0) found.add(word);
    }
  }
  return found;
}

function singularForms(plural: string): string[] {
  const word = plural.toLowerCase();
  const forms: string[] = [];
  if (word.endsWith("ies") && word.length > 4) forms.push(word.slice(0, -3) + "y");
  if (word.endsWith("s") && !word.endsWith("ss") && word.length > 2) forms.push(word.slice(0, -1));
  return forms;
}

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

type GuardedLiteral = { at: string; key: string; guarded: boolean };

/** Each file's literals, kept with the text they were read from: several passes ask for the same ones. */
const literalsOf = new Map<string, { text: string; calls: GuardedLiteral[] }>();

function tCallLiterals(path: string, text: string): GuardedLiteral[] {
  const read = literalsOf.get(path);
  if (read?.text === text) return read.calls;
  const calls = readCallLiterals(path, text);
  literalsOf.set(path, { text, calls });
  return calls;
}

/** Each literal a `t()` call prints, with its `file:line`; a literal is guarded when its branch, or an enclosing conditional, compares with 1. The walk goes down only. */
function readCallLiterals(path: string, text: string): GuardedLiteral[] {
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

type PluralFlag = { at: string; key: string; nouns: string[] };

/** The flagged calls in `text`: a counted plural noun after a `{token}`, neither guarded by a comparison with 1 nor covered by its file's singular key. */
function pluralFlags(
  path: string,
  text: string,
  counted: ReadonlySet<string>,
  cover?: { singulars: ReadonlySet<string>; always: ReadonlySet<string> },
): PluralFlag[] {
  const calls = tCallLiterals(path, text);
  const singulars = singularsIn(calls.map((call) => call.key));
  const held = cover === undefined ? undefined : new Set([...singulars, ...cover.singulars]);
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
    const atHand = held !== undefined && !cover!.always.has(call.key) ? held : singulars;
    if (nouns.every((noun) => singularForms(noun).some((form) => atHand.has(form)))) continue;
    flags.push({ at: call.at, key: call.key, nouns });
  }
  return flags.sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
}

function flagText(flag: PluralFlag): string {
  return `${flag.at}: ${JSON.stringify(flag.key)} (plural "${flag.nouns.join('", "')}")`;
}

const COUNT_WORD_MODULES = new Set(["game/countWords.ts", "game/connectionWords.ts"]);
function importsCountWords(text: string): boolean {
  return /from\s+["'][^"']*countWords\.ts["']/.test(text) || /from\s+["'][^"']*connectionWords\.ts["']/.test(text);
}


function guardedPairFlags(path: string, text: string, counted: ReadonlySet<string>): PluralFlag[] {
  const pattern = /\{[^{}]*\}\s+([A-Za-z]+)/g;
  const flags: PluralFlag[] = [];
  for (const call of tCallLiterals(path, text)) {
    if (!call.guarded) continue;
    pattern.lastIndex = 0;
    let match: RegExpExecArray | null;
    const nouns: string[] = [];
    while ((match = pattern.exec(call.key)) !== null) {
      const forms = singularForms(match[1]!);
      if (forms.some((form) => counted.has(form))) nouns.push(match[1]!);
    }
    if (nouns.length > 0) flags.push({ at: call.at, key: call.key, nouns });
  }
  return flags.sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
}


function titleMoreFlags(path: string, text: string): { at: string; key: string }[] {
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const file = ts.createSourceFile(path, text, options, false, path.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: { at: string; key: string }[] = [];
  const pattern = /\{[^{}]*\}\s+more\s+([A-Za-z]+)/;
  const branch = (node: ts.Node, guarded: boolean, inTitle: boolean): void => {
    if (ts.isParenthesizedExpression(node)) return branch(node.expression, guarded, inTitle);
    if (ts.isConditionalExpression(node)) {
      const holds = guarded || conditionComparesWithOne(node.condition);
      branch(node.whenTrue, holds, inTitle);
      branch(node.whenFalse, holds, inTitle);
      branch(node.condition, guarded, inTitle);
      return;
    }
    if (
      ts.isBinaryExpression(node) &&
      (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken || node.operatorToken.kind === ts.SyntaxKind.BarBarToken)
    ) {
      branch(node.left, guarded, inTitle);
      branch(node.right, guarded, inTitle);
      return;
    }
    if (inTitle && !guarded && ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "t") {
      const first = node.arguments[0];
      if (first !== undefined && (ts.isStringLiteral(first) || ts.isNoSubstitutionTemplateLiteral(first))) {
        const match = pattern.exec(first.text);
        const noun = match?.[1] ?? "";
        if (noun.length > 2 && noun.endsWith("s") && !noun.endsWith("ss")) {
          const line = file.getLineAndCharacterOfPosition(first.getStart(file)).line + 1;
          out.push({ at: `${relative(SRC, path)}:${String(line)}`, key: first.text });
        }
      }
    }
    ts.forEachChild(node, (child) => branch(child, guarded, inTitle));
  };
  const visit = (node: ts.Node, inTitle: boolean): void => {
    if (ts.isJsxAttribute(node) && node.name.getText(file) === "title") {
      ts.forEachChild(node, (child) => branch(child, false, true));
      return;
    }
    ts.forEachChild(node, (child) => visit(child, inTitle));
  };
  visit(file, false);
  return out.sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
}

function staleRows(rows: readonly { key: string }[], keys: ReadonlySet<string>): string[] {
  return rows.filter((row) => !keys.has(row.key)).map((row) => row.key);
}

/** The flagged keys whose number is never 1, each with a line saying why; where the noun agrees with another number (`1 of 30 cards`), the reason names it. */
const NEVER_ONE: readonly { key: string; reason: string }[] = [
  { key: "{price} Jlore · {slots} cosmetics · one is always {rarity} or better", reason: "a cosmetic pack holds 5 cosmetics" },
  {
    key: "The Shop's Featured section sells a few cosmetics by name. Everyone sees the same ones, and they change every {days} days.",
    reason: "the featured cosmetics stand for 2 days",
  },
  { key: "{count} players. A better place earns more rating.", reason: "a Battlegrounds game seats 8" },
  { key: "{count} players, and no rating at stake.", reason: "a Battlegrounds game seats 8" },
  { key: "After {turns} turns, counting both players', the player with more Valor wins.", reason: "the turn cap is 60" },
  { key: "A trio is {count} decks with no card in common, for Conquest.", reason: "a Conquest trio holds 3 decks" },
  { key: "At least {floor} of your {size} cards come from {set}.", reason: "the floor is 15 cards of a 30-card deck" },
  { key: "Deck: {count} cards", reason: "a level's generated deck fills its 25+ rarity slots" },
  {
    key: "It goes on without you. Come back within {seconds} seconds or it counts as a loss.",
    reason: "the disconnect grace is 60 seconds",
  },
  { key: "Remove {count} cards", reason: "the campfire always removes 2 cards" },
  { key: "The {count} decks side by side", reason: "a Conquest trio holds 3 decks" },
  {
    key: "Trio code copied. Paste it anywhere to share this trio and its {count} decks.",
    reason: "a Conquest trio holds 3 decks",
  },
  { key: "What you watch runs {seconds} seconds behind the game.", reason: "the spectate delay is 5 seconds" },
  {
    key: "Your friends can always watch your online games, {seconds} seconds behind. To stop someone watching, remove them as a friend or block them.",
    reason: "the spectate delay is 5 seconds",
  },
  {
    key: "Win a game with each of your {count} decks. A deck that wins is locked.",
    reason: "a Conquest trio holds 3 decks",
  },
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
  { key: "{count} packs", reason: "the pity thresholds are 10, 20 and 30 packs" },
  { key: "{count}/{size} cards", reason: "the noun agrees with {size}, the deck's 30 cards" },
  { key: "{count}/{size} decks", reason: "the noun agrees with {size}, the trio's 3 slots" },
  { key: "{deck}, {count} of {size} cards, {status}, not saved yet", reason: "the noun agrees with {size}, the deck's 30 cards" },
  { key: "{deck}, {count} of {size} cards, {status}", reason: "the noun agrees with {size}, the deck's 30 cards" },
  { key: "{deck} has {size} cards. Take one out to add another.", reason: "the noun agrees with {size}, the deck's 25 cards" },
  {
    key: "{count} of {total} cards, not complete",
    reason: "the noun agrees with {total}, the assault deck's 25 cards",
  },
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
  {
    key: "It goes on without you. After {seconds} seconds a bot plays your seat until you come back. If you concede, you're out at once, in the lowest place left.",
    reason: "the disconnect grace is 60 seconds",
  },
  {
    key: "{min} to {max} players: friends, and bots in the seats left. It doesn't change your rating.",
    reason: "a custom lobby seats 2 to 8",
  },
  {
    key: "Up to {players} players each pick 1 of {heroes} heroes. Every round you shop, then your warband fights another player's by itself. The last player left wins.",
    reason: "a game of Battlegrounds seats up to 8",
  },
  {
    key: "A card's strongest form, a Unit with {factor} times its Attack and Health. {copies} copies of a Unit make one",
    reason: "three copies fuse",
  },
  {
    key: "{copies} copies of a Unit become one Radiant copy with {factor} times its Attack and Health. It keeps what the copies gained.",
    reason: "three copies fuse",
  },
  {
    key: "There is a limit on the damage of one fight until {alive} players are left. At 0 Health you're out, and the later you go out, the better your place.",
    reason: "the limit ends with 4 players left",
  },
];

const NEVER_ONE_KEYS: ReadonlySet<string> = new Set(NEVER_ONE.map((row) => row.key));

let cachedHelperSingulars: Set<string> | undefined;

function helperSingulars(): Set<string> {
  if (cachedHelperSingulars === undefined) {
    cachedHelperSingulars = singularsIn(
      [...COUNT_WORD_MODULES].flatMap((name) => {
        const at = join(SRC, name);
        return tCallLiterals(at, readFileSync(at, "utf8")).map((call) => call.key);
      }),
    );
  }
  return cachedHelperSingulars;
}

let cachedFlags: PluralFlag[] | undefined;

function livePluralFlags(): PluralFlag[] {
  if (cachedFlags !== undefined) return cachedFlags;
  const calls = sources(SRC).flatMap((path) => {
    const text = readFileSync(path, "utf8");
    return text.includes("t(") ? tCallLiterals(path, text) : [];
  });
  const counted = new Set([...singularsIn(calls.map((call) => call.key)), ...SINGULAR_SEEDS]);
  const cover = { singulars: helperSingulars(), always: NEVER_ONE_KEYS };
  cachedFlags = sources(SRC)
    .flatMap((path) => {
      const text = readFileSync(path, "utf8");
      if (!text.includes("t(")) return [];
      return pluralFlags(path, text, counted, importsCountWords(text) ? cover : undefined);
    })
    .sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
  return cachedFlags;
}

let cachedGuardedPairs: PluralFlag[] | undefined;

function liveGuardedPairFlags(): PluralFlag[] {
  if (cachedGuardedPairs !== undefined) return cachedGuardedPairs;
  const calls = sources(SRC).flatMap((path) => {
    const text = readFileSync(path, "utf8");
    return text.includes("t(") ? tCallLiterals(path, text) : [];
  });
  const counted = new Set([...singularsIn(calls.map((call) => call.key)), ...SINGULAR_SEEDS]);
  cachedGuardedPairs = sources(SRC)
    .flatMap((path) => {
      if (COUNT_WORD_MODULES.has(relative(SRC, path).split("\\").join("/"))) return [];
      const text = readFileSync(path, "utf8");
      return text.includes("t(") ? guardedPairFlags(path, text, counted) : [];
    })
    .sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
  return cachedGuardedPairs;
}

let cachedMoreTitles: { at: string; key: string }[] | undefined;

function liveTitleMoreFlags(): { at: string; key: string }[] {
  if (cachedMoreTitles !== undefined) return cachedMoreTitles;
  cachedMoreTitles = sources(SRC)
    .flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return text.includes("title=") ? titleMoreFlags(path, text) : [];
    })
    .sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0));
  return cachedMoreTitles;
}

describe("WRITING.md a count that can be 1 reads in the singular", () => {
  // The pass over every source is setup, not an assertion: it runs here, once, so a loaded
  // runner does not spend the first test's own budget on it.
  // One hook per pass, each with its own hook timeout.
  beforeAll(() => {
    livePluralFlags();
  });
  beforeAll(() => {
    liveGuardedPairFlags();
  });
  beforeAll(() => {
    liveTitleMoreFlags();
  });

  it("the scan flags a bare plural, names its file and line, and passes the fixed shapes", () => {
    const counted = new Set([...singularsIn(["{n} game", "{n} enemy"]), ...SINGULAR_SEEDS]);
    const probe = join(SRC, "probe.tsx");
    expect(pluralFlags(probe, 'const games = t("{n} games", { n });', counted).map(flagText)).toEqual([
      'probe.tsx:1: "{n} games" (plural "games")',
    ]);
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
    expect(staleRows([{ key: "{n} games" }], new Set(["{n} games"]))).toEqual([]);
    expect(staleRows([{ key: "{n} games" }], new Set(["{n} cards"]))).toEqual(["{n} games"]);
  });

  it("the scan flags a guarded pair outside the helper modules, and an unguarded more title", () => {
    const counted = new Set([...singularsIn(["{n} game", "{n} enemy"]), ...SINGULAR_SEEDS]);
    const probe = join(SRC, "probe.tsx");
    expect(
      guardedPairFlags(probe, "const games = n === 1 ? t(`{n} game`, { n }) : t(`{n} games`, { n });", counted).map(flagText),
    ).toEqual(['probe.tsx:1: "{n} games" (plural "games")']);
    expect(guardedPairFlags(probe, 'const line = t("{name} invites you to a lobby");', counted)).toEqual([]);
    expect(
      titleMoreFlags(probe, 'const el = <b title={t("{count} more effects", { count })} />;').map(
        ({ at, key }) => `${at}: ${JSON.stringify(key)}`,
      ),
    ).toEqual(['probe.tsx:1: "{count} more effects"']);
    expect(
      titleMoreFlags(
        probe,
        'const el = <b title={n === 1 ? t("{count} more effect", { count }) : t("{count} more effects", { count })} />;',
      ),
    ).toEqual([]);
    expect(titleMoreFlags(probe, 'const el = <b note={t("{luck} more times", { luck })} />;')).toEqual([]);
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

  it("every guarded singular/plural pair lives in a count-word helper module", () => {
    expect(liveGuardedPairFlags().map(flagText)).toEqual([]);
  });

  it('no title reads an unguarded "{token} more {plural}"', () => {
    expect(liveTitleMoreFlags().map(({ at, key }) => `${at}: ${JSON.stringify(key)}`)).toEqual([]);
  });
});
