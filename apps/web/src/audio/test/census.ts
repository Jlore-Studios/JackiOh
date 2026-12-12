// Test helper (not a test file): R5188001's census of the sounds each card part adds (sound-space.test.ts).
// Pure: it reads tables the test hands it, never the disk.

import type { Rarity } from "@jackioh/shared";

import { CENSUS_SOUND_FLOOR, CENSUS_VOICE_CEILING } from "../constants.ts";
import { isRecord } from "../../wire/json.ts";

/** An effect's unit is its hook's name behind this; every other unit is a line. */
const EFFECT_UNIT = "fx:";
/** R5200000: the units a cast-only card may have: its cast's lines and its cast's effect. */
const CAST_UNIT = /^(fx:)?cast\d*$/;
/** R5200000: a cast's effect units, its one effect or each effect of its list (R5192000). */
const CAST_EFFECT_UNIT = /^fx:cast\d*$/;
/** R5200000: the effects a cast can always hold, its one effect, when it has fewer. */
const CAST_EFFECTS_MIN = 1;

/** The name of a hook's `i`th line: a trigger's `trigger1` on (R1088), a pool's `play`, `play2` on (R5188000). */
function lineName(hook: string, i: number): string {
  if (hook === "trigger") return `trigger${i + 1}`;
  return i === 0 ? hook : `${hook}${i + 1}`;
}

/** One card's sounds as `census-baseline.json` keeps them: line names and `fx:<hook>`, `fx:<hook>2`… (R5192000). Sorted. */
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
    const effect = assignment.effect;
    if (Array.isArray(effect)) {
      effect.forEach((_, i) => units.push(i === 0 ? `${EFFECT_UNIT}${hook}` : `${EFFECT_UNIT}${hook}${i + 1}`));
    } else if (effect !== undefined) {
      units.push(`${EFFECT_UNIT}${hook}`);
    }
  }
  return units.sort();
}

/** The ids `first` to `last` inclusive, in catalog order; throws on an unknown id or reversed range. */
export function idsIn([first, last]: readonly [string, string], ids: readonly string[]): string[] {
  const from = ids.indexOf(first);
  const to = ids.indexOf(last);
  if (from < 0) throw new Error(`census: ${first} is not a catalog id`);
  if (to < 0) throw new Error(`census: ${last} is not a catalog id`);
  if (to < from) throw new Error(`census: ${first} comes after ${last} in the catalog`);
  return ids.slice(from, to + 1);
}

/**
 * R5188001: a line per card of `ids` whose units added since `baseline` fall below CENSUS_SOUND_FLOOR or
 * whose lines pass CENSUS_VOICE_CEILING. R5200000: a `castOnly` card's floor is its cast's effects (R5192000,
 * at least one); it is reported when its rarity's floor already fits its cast, or it sounds on another hook.
 * R6718000: `floorRebate` excuses sounds a ruling took away again, per card; the ceiling still holds those
 * cards. It stays empty except for the ruling that names its cards, so this helper holds no set's own rule.
 */
export function census(
  ids: readonly string[],
  now: Readonly<Record<string, readonly string[]>>,
  baseline: Readonly<Record<string, readonly string[]>>,
  rarityOf: (id: string) => Rarity,
  castOnly: ReadonlySet<string> = new Set(),
  floorRebate: Readonly<Record<string, number>> = {},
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
    const rebate = floorRebate[id] ?? 0;
    if (rebate > 0) {
      floor = Math.max(0, floor - rebate);
      floorName = `the ${rarity} floor minus its rebate of ${rebate}`;
    }
    if (castOnly.has(id)) {
      const effects = (now[id] ?? []).filter((unit) => CAST_EFFECT_UNIT.test(unit)).length;
      const cast = ceiling + Math.max(effects, CAST_EFFECTS_MIN);
      if (floor <= cast) problems.push(`${id}: listed as cast-only, but its cast holds the ${rarity} floor of ${floor}`);
      const other = (now[id] ?? []).filter((unit) => !CAST_UNIT.test(unit));
      if (other.length > 0) problems.push(`${id}: listed as cast-only, but it sounds on ${other.join(", ")}`);
      floor = Math.min(floor, cast);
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

/** R5200000: a line per added line of `ids` whose words (`lineWords`) another line of `cards` repeats. */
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
