// Test helper (not a test file): R5188001's census of the sounds each card part adds (sound-space.test.ts).
// Pure: it reads tables the test hands it, never the disk.

import type { Rarity } from "@jackioh/shared";

import { CENSUS_SOUND_FLOOR, CENSUS_VOICE_CEILING } from "../constants.ts";
import { isRecord } from "../../wire/json.ts";

/** An effect's unit is its hook's name behind this; every other unit is a line. */
const EFFECT_UNIT = "fx:";
/** R5200000: the units a cast-only card may have: its cast's lines and its cast's effect. */
const CAST_UNIT = /^(fx:)?cast\d*$/;
/**
 * R5200000: the fewest effects a cast-only card's floor counts on its cast: one, a single effect or a list's
 * first. A list's others count beside it (R5195000) and raise that floor with it.
 */
const CAST_EFFECTS = 1;

/** The name of a hook's `i`th line: a trigger's `trigger1` on (R1088), a pool's `play`, `play2` on (R5188000). */
function lineName(hook: string, i: number): string {
  if (hook === "trigger") return `trigger${i + 1}`;
  return i === 0 ? hook : `${hook}${i + 1}`;
}

/**
 * One card's sounds, as `census-baseline.json` keeps them, from its `card-audio.json5` entry with its
 * words joined in (`withVoiceText`): each line a voiced hook speaks by its line's name (a trigger's
 * `trigger1` on, a pool's `play`, `play2` on, a single line's `play`) and each hook's effect as
 * `fx:<hook>`, each further effect of a list as `fx:<hook>2`, `fx:<hook>3` on (R5195000). Sorted.
 */
export function soundUnits(entry: unknown): string[] {
  const units: string[] = [];
  for (const [hook, assignment] of Object.entries(isRecord(entry) ? entry : {})) {
    if (!isRecord(assignment)) continue;
    if (assignment.voice !== undefined) {
      const lines = assignment.lines;
      if (Array.isArray(lines)) {
        lines.forEach((_, i) => units.push(lineName(hook, i)));
      } else {
        units.push(hook);
      }
    }
    // R5195000: each effect of a list counts, the first under a single effect's unit.
    const effect = assignment.effect;
    if (Array.isArray(effect)) {
      effect.forEach((_, i) => units.push(i === 0 ? `${EFFECT_UNIT}${hook}` : `${EFFECT_UNIT}${hook}${i + 1}`));
    } else if (effect !== undefined) {
      units.push(`${EFFECT_UNIT}${hook}`);
    }
  }
  return units.sort();
}

/** The ids from `first` to `last`, both included, in `ids`' (the catalog's) order. Throws on an unknown id or a reversed range. */
export function idsIn([first, last]: readonly [string, string], ids: readonly string[]): string[] {
  const from = ids.indexOf(first);
  const to = ids.indexOf(last);
  if (from < 0) throw new Error(`census: ${first} is not a catalog id`);
  if (to < 0) throw new Error(`census: ${last} is not a catalog id`);
  if (to < from) throw new Error(`census: ${first} comes after ${last} in the catalog`);
  return ids.slice(from, to + 1);
}

/**
 * R5188001: one line per card of `ids` whose sounds added since `baseline` (a unit `now` has that the
 * baseline's entry does not) fall below its rarity's CENSUS_SOUND_FLOOR, or whose lines among them pass
 * its CENSUS_VOICE_CEILING; none when every card is within both. R5200000: a card in `castOnly` sounds on
 * its cast alone, so its floor is its cast's effects added (one at least) and its whole ceiling of lines
 * when that is lower; it is reported when its rarity's floor fits its cast already, when its sounds added
 * meet its rarity's floor (R5195000: its list counted effect by effect carries it, so it needs no listing),
 * or when it sounds on any other hook.
 */
export function census(
  ids: readonly string[],
  now: Readonly<Record<string, readonly string[]>>,
  baseline: Readonly<Record<string, readonly string[]>>,
  rarityOf: (id: string) => Rarity,
  castOnly: ReadonlySet<string> = new Set(),
): string[] {
  const problems: string[] = [];
  for (const id of ids) {
    const before = new Set(baseline[id] ?? []);
    const added = (now[id] ?? []).filter((unit) => !before.has(unit));
    const lines = added.filter((unit) => !unit.startsWith(EFFECT_UNIT)).length;
    const rarity = rarityOf(id);
    const ceiling = CENSUS_VOICE_CEILING[rarity];
    let floor = CENSUS_SOUND_FLOOR[rarity];
    let floorName = `the ${rarity} floor`;
    if (castOnly.has(id)) {
      if (floor <= ceiling + CAST_EFFECTS) {
        problems.push(`${id}: listed as cast-only, but a ${rarity}'s cast holds its floor`);
      } else if (added.length >= floor) {
        problems.push(`${id}: listed as cast-only, but its ${added.length} sounds added meet the ${rarity} floor of ${floor}`);
      }
      const other = (now[id] ?? []).filter((unit) => !CAST_UNIT.test(unit));
      if (other.length > 0) problems.push(`${id}: listed as cast-only, but it sounds on ${other.join(", ")}`);
      // R5195000: each effect the list adds raises the floor with it, so the lines still owe the whole ceiling.
      const effects = added.length - lines;
      floor = Math.min(floor, ceiling + Math.max(CAST_EFFECTS, effects));
      floorName = `the cast-only ${rarity} floor`;
    }
    if (added.length < floor) problems.push(`${id}: ${added.length} sounds added, below ${floorName} of ${floor}`);
    if (lines > ceiling) problems.push(`${id}: ${lines} lines added, above the ${rarity} ceiling of ${ceiling}`);
  }
  return problems;
}

/** R5200000: a line's words, as the repeat check compares them: lower case, letters and single spaces only. */
export function lineWords(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^a-z\s]/g, "")
    .split(/\s+/)
    .filter((word) => word !== "")
    .join(" ");
}

/** R5200000: each line a joined `card-audio.json5` entry speaks, as `[its line's name, its words]`. */
export function lineTexts(entry: unknown): [string, string][] {
  const texts: [string, string][] = [];
  for (const [hook, assignment] of Object.entries(isRecord(entry) ? entry : {})) {
    if (!isRecord(assignment) || assignment.voice === undefined) continue;
    const lines = assignment.lines;
    if (Array.isArray(lines)) {
      lines.forEach((text, i) => {
        if (typeof text === "string") texts.push([lineName(hook, i), text]);
      });
    } else if (typeof assignment.text === "string") {
      texts.push([hook, assignment.text]);
    }
  }
  return texts;
}

/**
 * R5200000: one line per line a card of `ids` added since `baseline` whose words (`lineWords`) another line
 * of `cards`, the joined entries, also has, its own card's lines among them; none when every added line's
 * words are its own.
 */
export function repeatedLines(
  ids: readonly string[],
  cards: Readonly<Record<string, unknown>>,
  baseline: Readonly<Record<string, readonly string[]>>,
): string[] {
  const holders = new Map<string, string[]>();
  for (const [id, entry] of Object.entries(cards)) {
    for (const [line, text] of lineTexts(entry)) {
      const words = lineWords(text);
      holders.set(words, [...(holders.get(words) ?? []), `${id}-${line}`]);
    }
  }
  const problems: string[] = [];
  for (const id of ids) {
    const before = new Set(baseline[id] ?? []);
    for (const [line, text] of lineTexts(cards[id])) {
      if (before.has(line)) continue;
      const key = `${id}-${line}`;
      const others = (holders.get(lineWords(text)) ?? []).filter((holder) => holder !== key);
      if (others.length > 0) problems.push(`${key}: "${text}" repeats ${others.join(", ")}`);
    }
  }
  return problems;
}
