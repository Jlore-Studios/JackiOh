// R5188001: the room the card parts' sounds may take. The three sound tables fit a gzip cap, as the
// first load fits its own (net/first-load.test.ts, #3499), and every card in the census's ranges adds
// at least its rarity's floor of sounds and at most its ceiling of lines since census-baseline.json,
// the sounds `main` had before R5188000.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

import JSON5 from "json5";
import { describe, expect, it } from "vitest";

import type { Rarity } from "@jackioh/shared";

import { CATALOG } from "../wire/cards.ts";
import { isRecord } from "../wire/json.ts";
import { CENSUS_SOUND_FLOOR, CENSUS_VOICE_CEILING, SOUND_TABLES_GZIP_BUDGET_BYTES } from "./constants.ts";
import { withVoiceText } from "./soundTables.ts";
import { census, idsIn, lineWords, repeatedLines, soundUnits } from "./test/census.ts";
import { censusSetFaults, parseCensusSet, readCensusSets } from "./test/censusSets.ts";
import baselineJson from "./census-baseline.json";

const AUDIO = dirname(fileURLToPath(import.meta.url));
/** The sound tables the client loads with its first sound (soundTables.ts). */
const SOUND_TABLES = ["card-audio.json5", "voice-text.json", "voice-manifest.json"] as const;

/** What the census holds per set, one file each in `census/` (#6050): a card part edits its own set's. */
const CENSUS_SETS = readCensusSets();

/**
 * R5188001: the cards each card part has given its sounds, one range of catalog ids per line, both
 * ends included. A part adds its own range to its set's file as it lands.
 */
const CENSUS_RANGES: readonly (readonly [string, string])[] = CENSUS_SETS.flatMap(({ ranges }) => ranges);

/**
 * R5200000: the census's cards that sound on their cast alone: a Spell, Field Spell, Trap or Field Trap
 * that deals no damage and has no turn hook, Whenever or delayed effect (a Trap's trigger is its cast,
 * R2783000), held to its cast's effect and its ceiling of lines. Each card part lists its own in its set's file.
 */
const CENSUS_CAST_ONLY: readonly string[] = CENSUS_SETS.flatMap(({ castOnly }) => castOnly);

/**
 * R5200000: words in a card's text that name a turn hook's or a delayed effect's moment, or a Whenever,
 * so mark a card that sounds on more than its cast. S #153 Stimmycheck's "At the end of this turn" is a
 * delayed step its `delayed` hook sounds (R5189000), and it was once listed in CENSUS_CAST_ONLY (#5610).
 */
const NOT_CAST_ONLY_WORDS = /\bat the (start|end) of\b|\bwhenever\b/i;

/** R5200000: listed cards whose text holds NOT_CAST_ONLY_WORDS though no hook of theirs fires on them, with why. */
const CAST_ONLY_DESPITE_WORDS: Readonly<Record<string, string>> = Object.assign(
  {},
  ...CENSUS_SETS.map(({ castOnlyDespiteWords }) => castOnlyDespiteWords),
);

const BASELINE = baselineJson as Readonly<Record<string, readonly string[]>>;
const CATALOG_IDS = Object.keys(CATALOG);

/**
 * R6718000: the Classic and Classic+ cards whose `play` pools this issue removed, each with the number
 * of pool lines taken away (`classicplus-037` had two). The census holds each to its rarity's floor
 * minus those lines: the owner wants only the play line taken away, and no other sound added to make
 * up for it. Every other card passes an empty rebate.
 */
const R6718000_REMOVED_PLAY_LINES: Readonly<Record<string, number>> = {
  "classic-033": 1,
  "classic-045": 1,
  "classic-056": 1,
  "classic-080": 1,
  "classic-085": 1,
  "classicplus-012": 1,
  "classicplus-013": 1,
  "classicplus-037": 2,
  "classicplus-046": 1,
  "classicplus-048": 1,
  "classicplus-075": 1,
};

function read(file: string): string {
  return readFileSync(join(AUDIO, file), "utf8");
}

/** Every card's `card-audio.json5` entry with its words joined in (`withVoiceText`), by its id. */
function joinedCards(): Record<string, unknown> {
  const joined = withVoiceText(JSON5.parse(read("card-audio.json5")), JSON.parse(read("voice-text.json")));
  return isRecord(joined) && isRecord(joined.cards) ? joined.cards : {};
}

/** Every card's sounds now, as census-baseline.json keeps them. */
function soundsNow(): Record<string, string[]> {
  return Object.fromEntries(Object.entries(joinedCards()).map(([id, entry]) => [id, soundUnits(entry)]));
}

/** The ids of every census range, in order. */
function censusIds(): string[] {
  return CENSUS_RANGES.flatMap((range) => idsIn(range, CATALOG_IDS));
}

function rarityOf(id: string): Rarity {
  const rarity = CATALOG[id]?.rarity;
  if (rarity === undefined) throw new Error(`${id}: not in the catalog`);
  return rarity;
}

describe("the sound tables' room (R5188001)", () => {
  it("R5188001 R5663000 R5677001 R7758001 R8144001 R9663170 the three sound tables fit SOUND_TABLES_GZIP_BUDGET_BYTES gzipped", () => {
    const sizes = SOUND_TABLES.map((file) => gzipSync(readFileSync(join(AUDIO, file))).length);
    const total = sizes.reduce((sum, size) => sum + size, 0);
    // Each table holds what it did on `main` before R5188000 or more (90,954 bytes in all then).
    expect(total).toBeGreaterThan(90_000);
    expect(total, `${SOUND_TABLES.map((file, i) => `${file} ${String(sizes[i])}`).join(", ")}`).toBeLessThanOrEqual(
      SOUND_TABLES_GZIP_BUDGET_BYTES,
    );
  });

  it("R5188001 every set in the catalog has its file in census/, and a file only its own set's cards (#6050)", () => {
    expect(censusSetFaults(CENSUS_SETS, CATALOG_IDS)).toEqual([]);
    // A set with no file, a file for no set and another set's card in a file are each named.
    const core = parseCensusSet("core", '{ ranges: [["core-001", "classic-002"]], castOnly: ["core-005"], castOnlyDespiteWords: {}, silentHooks: { "meditative-001": ["whenever"] } }');
    const none = parseCensusSet("nosuchset", "{ ranges: [], castOnly: [], castOnlyDespiteWords: {}, silentHooks: {} }");
    expect(censusSetFaults([core, none], ["core-001", "core-005", "classic-002", "meditative-001"])).toEqual([
      "classic: no census/classic.json5",
      "meditative: no census/meditative.json5",
      "core.json5: classic-002 belongs in classic.json5",
      "core.json5: meditative-001 belongs in meditative.json5",
      "nosuchset.json5: no catalog id starts with nosuchset-",
    ]);
  });

  it("R5188001 refuses a set's file with a key it does not know, a key missing or a hook no card has (#6050)", () => {
    const rest = "castOnly: [], castOnlyDespiteWords: {}, silentHooks: {}";
    expect(() => parseCensusSet("core", `{ ranges: [], range: [], ${rest} }`)).toThrow("core.json5: unknown keys range");
    expect(() => parseCensusSet("core", `{ ${rest} }`)).toThrow("core.json5: lacks ranges");
    expect(() => parseCensusSet("core", `{ ranges: [["core-001"]], ${rest} }`)).toThrow("core.json5: a range is not [first, last]");
    expect(() => parseCensusSet("core", '{ ranges: [], castOnly: [], castOnlyDespiteWords: {}, silentHooks: { "core-001": ["whenver"] } }')).toThrow(
      "core.json5: silentHooks names no hook of a card for core-001: whenver",
    );
  });

  it("R5188001 R5200000 every card in CENSUS_RANGES meets its rarity's floor and voice ceiling, a CENSUS_CAST_ONLY card its cast's", () => {
    const ids = censusIds();
    expect(new Set(ids).size, "no card is in two ranges").toBe(ids.length);
    expect(census(ids, soundsNow(), BASELINE, rarityOf, new Set(CENSUS_CAST_ONLY), R6718000_REMOVED_PLAY_LINES)).toEqual([]);
  });

  it("R5200000 R5192000 the census holds a cast-only card to its cast's effects and its ceiling of lines, and refuses one listed wrongly", () => {
    const baseline = { "core-004": ["attack", "death", "play"], "core-005": ["cast"], "core-006": ["cast"] };
    const rare = (): Rarity => "Rare";
    const cast = ["cast", "cast2", "fx:cast"];
    const listed = (id: string): ReadonlySet<string> => new Set([id]);
    // A Rare's cast holds one line of its pool and its effect: two sounds, one under its floor of three.
    expect(census(["core-005"], { "core-005": cast }, baseline, rare, listed("core-005"))).toEqual([]);
    expect(census(["core-005"], { "core-005": cast }, baseline, rare)).toEqual([
      `core-005: 2 sounds added, below the Rare floor of ${String(CENSUS_SOUND_FLOOR.Rare)}`,
    ]);
    // Listed, it still owes its cast's effect and its line.
    expect(census(["core-006"], { "core-006": ["cast", "fx:cast"] }, baseline, rare, listed("core-006"))).toEqual([
      "core-006: 1 sounds added, below the cast-only Rare floor of 2",
    ]);
    // A listed card that sounds on any other hook is refused, whatever it adds.
    expect(census(["core-005"], { "core-005": [...cast, "fx:hit"] }, baseline, rare, listed("core-005"))).toEqual([
      "core-005: listed as cast-only, but it sounds on fx:hit",
    ]);
    expect(census(["core-004"], { "core-004": ["attack", "death", "fx:hurt", "play"] }, baseline, rare, listed("core-004"))).toEqual([
      "core-004: listed as cast-only, but it sounds on attack, death, fx:hurt, play",
      "core-004: 1 sounds added, below the cast-only Rare floor of 2",
    ]);
    // R5192000: a cast of a wind-up, a release and a tail holds a Rare's floor with its line: listing it is a
    // mistake, though one effect of it would not.
    const sequence = ["cast", "cast2", "fx:cast", "fx:cast2", "fx:cast3"];
    expect(census(["core-005"], { "core-005": sequence }, baseline, rare, listed("core-005"))).toEqual([
      `core-005: listed as cast-only, but its cast holds the Rare floor of ${String(CENSUS_SOUND_FLOOR.Rare)}`,
    ]);
    expect(census(["core-005"], { "core-005": sequence }, baseline, rare)).toEqual([]);
    // A cast with no effect yet still owes its one.
    expect(census(["core-005"], { "core-005": ["cast", "cast2"] }, baseline, rare, listed("core-005"))).toEqual([
      "core-005: 1 sounds added, below the cast-only Rare floor of 2",
    ]);
    // A Common's cast holds its floor already: listing it is a mistake.
    expect(census(["core-005"], { "core-005": cast }, baseline, (): Rarity => "Common", listed("core-005"))).toEqual([
      `core-005: listed as cast-only, but its cast holds the Common floor of ${String(CENSUS_SOUND_FLOOR.Common)}`,
    ]);
  });

  it("R5200000 lists each CENSUS_CAST_ONLY card once, inside a census range", () => {
    const ids = new Set(censusIds());
    expect(new Set(CENSUS_CAST_ONLY).size, "CENSUS_CAST_ONLY names a card twice").toBe(CENSUS_CAST_ONLY.length);
    expect(CENSUS_CAST_ONLY.filter((id) => !ids.has(id)), "CENSUS_CAST_ONLY cards outside CENSUS_RANGES").toEqual([]);
  });

  it("R5200000 lists no card whose text names a turn's start or end or a Whenever", () => {
    const named = (id: string): boolean => {
      const def = CATALOG[id];
      return def !== undefined && NOT_CAST_ONLY_WORDS.test(`${def.base.text}\n${def.radiant.text}`);
    };
    expect(named("stinkyscape-153"), "S #153 Stimmycheck's delayed add").toBe(true);
    expect(CENSUS_CAST_ONLY.filter((id) => named(id) && !Object.hasOwn(CAST_ONLY_DESPITE_WORDS, id))).toEqual([]);
    expect(Object.keys(CAST_ONLY_DESPITE_WORDS).filter((id) => !CENSUS_CAST_ONLY.includes(id) || !named(id))).toEqual([]);
  });

  it("R5200000 repeatedLines finds an added line another line repeats word for word, its own card's included", () => {
    expect(lineWords("Wait... it's - ME!")).toBe("wait its me");
    const cards = {
      "core-004": { play: { voice: "v", text: "Old line." }, hurt: { voice: "v", text: "old LINE!" } },
      "core-005": { cast: { voice: "v", lines: ["Fresh words.", "Fresh, words"] } },
      "core-006": { cast: { voice: "v", text: "Mine alone." }, hit: { effect: "x" } },
    };
    const baseline = { "core-004": ["play"], "core-005": [], "core-006": [] };
    expect(repeatedLines(["core-004", "core-005", "core-006"], cards, baseline)).toEqual([
      'core-004-hurt: "old LINE!" repeats core-004-play',
      'core-005-cast: "Fresh words." repeats core-005-cast2',
      'core-005-cast2: "Fresh, words" repeats core-005-cast',
    ]);
  });

  it("R5200000 gives every line a card in CENSUS_RANGES added words no other line has", () => {
    expect(repeatedLines(censusIds(), joinedCards(), BASELINE)).toEqual([]);
  });

  it("R5188001 census-baseline.json is main's sounds before R5188000, by catalog card", () => {
    const now = soundsNow();
    const baselineIds = Object.keys(BASELINE);
    expect(baselineIds.length).toBeGreaterThan(1000);
    expect(baselineIds.filter((id) => !Object.hasOwn(CATALOG, id)), "baseline ids not in the catalog").toEqual([]);
    // Today's tables add to the baseline the four effect-only proof hooks (R5188000) and the card parts'
    // sounds, which each part's census reads the same way.
    const added = baselineIds.flatMap((id) => {
      const before = new Set(BASELINE[id]);
      return (now[id] ?? []).filter((unit) => !before.has(unit)).map((unit) => `${id} ${unit}`);
    });
    expect(added).toEqual(expect.arrayContaining(["core-033 fx:activate", "core-037 fx:startOfTurn", "core-091 fx:whenever", "core-093 fx:endOfTurn"]));
  });

  it("R5188001 the census reports a card below its floor and one above its ceiling", () => {
    const baseline = { "core-004": ["attack", "death", "play"], "core-005": ["cast"], "core-006": ["cast"] };
    const now = {
      // Common: one sound added, under its floor of two.
      "core-004": ["attack", "death", "fx:hurt", "play"],
      // Common: two lines added, over its ceiling of one, and three sounds, over its floor.
      "core-005": ["cast", "cast2", "fx:hit", "hit"],
      // Common: a line of a pool and an effect: within both.
      "core-006": ["cast", "cast2", "fx:cast"],
    };
    const common = (): Rarity => "Common";
    expect(census(["core-004", "core-005", "core-006"], now, baseline, common)).toEqual([
      `core-004: 1 sounds added, below the Common floor of ${String(CENSUS_SOUND_FLOOR.Common)}`,
      `core-005: 2 lines added, above the Common ceiling of ${String(CENSUS_VOICE_CEILING.Common)}`,
    ]);
    // A card new since the baseline counts every sound it has.
    expect(census(["core-007"], { "core-007": ["fx:play"] }, {}, (): Rarity => "Token")).toEqual([]);
    expect(census(["core-007"], { "core-007": ["play"] }, {}, (): Rarity => "Token")).toEqual([
      `core-007: 1 lines added, above the Token ceiling of ${String(CENSUS_VOICE_CEILING.Token)}`,
    ]);
  });

  it("R6718000 the removed play-pool lines rebate a Classic card's floor and nothing else", () => {
    const baseline = { "classic-033": ["play"], "core-004": ["attack"] };
    const common = (): Rarity => "Common";
    // Each added one line since the baseline: under the Common floor of two without the rebate.
    const now = { "classic-033": ["attack", "play"], "core-004": ["attack", "death"] };
    expect(census(["classic-033", "core-004"], now, baseline, common)).toEqual([
      "classic-033: 1 sounds added, below the Common floor of 2",
      "core-004: 1 sounds added, below the Common floor of 2",
    ]);
    // The rebate excuses the removed pool line: the Classic card passes, the other does not.
    const rebate = { "classic-033": 1 };
    expect(census(["classic-033", "core-004"], now, baseline, common, new Set(), rebate)).toEqual([
      "core-004: 1 sounds added, below the Common floor of 2",
    ]);
    // The ceiling still holds a rebated card: two added lines over the Common ceiling of one.
    expect(
      census(["classic-033"], { "classic-033": ["attack", "death", "play"] }, baseline, common, new Set(), rebate),
    ).toEqual(["classic-033: 2 lines added, above the Common ceiling of 1"]);
    // A rebated floor of zero holds a card that added nothing since the baseline.
    const token = (): Rarity => "Token";
    expect(census(["classic-033"], { "classic-033": ["play"] }, baseline, token, new Set(), rebate)).toEqual([]);
  });

  it("R5188001 a range is catalog ids in catalog order", () => {
    const ids = ["core-001", "core-002", "core-002-1", "core-003"];
    expect(idsIn(["core-002", "core-003"], ids)).toEqual(["core-002", "core-002-1", "core-003"]);
    expect(idsIn(["core-001", "core-001"], ids)).toEqual(["core-001"]);
    expect(() => idsIn(["core-003", "core-001"], ids)).toThrow("core-003 comes after core-001");
    expect(() => idsIn(["core-001", "core-999"], ids)).toThrow("core-999 is not a catalog id");
    expect(() => idsIn(["nope", "core-001"], ids)).toThrow("nope is not a catalog id");
    // The catalog's own order: a set's cards and its tokens run on from its first id.
    expect(idsIn(["core-001", "core-003"], CATALOG_IDS)[0]).toBe("core-001");
  });

  it("R5188001 R5192000 soundUnits counts each line of a pool and each effect of a list", () => {
    expect(
      soundUnits({
        play: { voice: "v", lines: ["a", "b", "c"], effect: ["x", "y"] },
        trigger: { voice: "v", lines: ["t"] },
        hurt: { voice: "v", text: "Ow." },
        hit: { effect: "z" },
      }),
    ).toEqual(["fx:hit", "fx:play", "fx:play2", "hurt", "play", "play2", "play3", "trigger1"]);
  });

  it("R5192000 a single effect made a list keeps its unit and adds the list's others", () => {
    expect(soundUnits({ cast: { voice: "v", text: "x", effect: ["w", "e", "t"] } })).toEqual(["cast", "fx:cast", "fx:cast2", "fx:cast3"]);
    const common = (): Rarity => "Common";
    const baseline = { "core-006": ["cast", "fx:cast"] };
    // A cast's one effect grown to a wind-up, a release and a tail adds two sounds: the Common floor.
    expect(census(["core-006"], { "core-006": ["cast", "fx:cast", "fx:cast2", "fx:cast3"] }, baseline, common)).toEqual([]);
    expect(census(["core-006"], { "core-006": ["cast", "fx:cast", "fx:cast2"] }, baseline, common)).toEqual([
      `core-006: 1 sounds added, below the Common floor of ${String(CENSUS_SOUND_FLOOR.Common)}`,
    ]);
  });

  it("R5193000 a sequence grown from one effect adds the effects after its first", () => {
    expect(soundUnits({ cast: { voice: "v", text: "a", effect: ["w", "x", "t"] } })).toEqual([
      "cast",
      "fx:cast",
      "fx:cast2",
      "fx:cast3",
    ]);
    const baseline = { "core-004": ["cast", "fx:cast"] };
    const rare = (): Rarity => "Rare";
    // The single effect became the release of a wind-up, release and tail: two sounds added, under a Rare's three.
    expect(census(["core-004"], { "core-004": ["cast", "fx:cast", "fx:cast2", "fx:cast3"] }, baseline, rare)).toEqual([
      `core-004: 2 sounds added, below the Rare floor of ${String(CENSUS_SOUND_FLOOR.Rare)}`,
    ]);
    // A line of a pool beside it reaches the floor.
    expect(census(["core-004"], { "core-004": ["cast", "cast2", "fx:cast", "fx:cast2", "fx:cast3"] }, baseline, rare)).toEqual([]);
  });

  it("R5193000 gives no sound to a Classic+ hook that runs every time but acts only when a condition holds", () => {
    // R2783000 marks a hook that fizzles, so a sound here would play on every turn or event it does nothing.
    const silent: readonly (readonly [string, string, string])[] = [
      ["classicplus-012-8", "whenever", "its condition is read in run"],
      ["classicplus-018", "startOfTurn", "it tributes itself only with no Field Spell or Trap of yours"],
      ["classicplus-019-5", "startOfTurn", "it attacks only while Berserk"],
      ["classicplus-019-5", "endOfTurn", "it attacks only while Berserk"],
      ["classicplus-033", "whenever", "its condition is read in run"],
      ["classicplus-034", "endOfTurn", "it locks only in its end-of-turn mode"],
      ["classicplus-034", "whenever", "its condition is read in run"],
      ["classicplus-037", "endOfTurn", "it casts only after a non-Unit you played that turn"],
      ["classicplus-037", "whenever", "its condition is read in run"],
      ["classicplus-073-1", "whenAttacks", "it transforms only a Unit it attacks"],
    ];
    const now = soundsNow();
    const sounding = silent.flatMap(([id, hook, why]) =>
      (now[id] ?? [])
        .filter((unit) => new RegExp(`^(fx:)?${hook}\\d*$`).test(unit))
        .map((unit) => `${id} ${unit}: ${why}`),
    );
    expect(sounding).toEqual([]);
  });

  it("R5189001 the census counts a line and an effect on the hooks R5189000 marks", () => {
    expect(soundUnits({ kind: "unit", whenAttacks: { voice: "v", text: "Go.", effect: "e" }, delayed: { effect: "e" } })).toEqual([
      "fx:delayed",
      "fx:whenAttacks",
      "whenAttacks",
    ]);
  });
});
