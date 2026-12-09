// Test helper (not a test file): the census's lists, one file per set in apps/web/src/audio/census/ (#6050).
// What sound-space.test.ts and voice-lines.test.ts hold per set (R5188001's ranges, R5200000's cast-only
// cards, R2783000's silent hooks) lives in `<set>.json5`, where `<set>` is what a catalog id starts with,
// so two sets' sound issues edit two files and never the same lines. `parseCensusSet` and
// `censusSetFaults` are pure; `readCensusSets` reads the folder.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";

import { isRecord } from "../../wire/json.ts";
import { CARD_HOOK_NAMES } from "../constants.ts";
import type { CardHook } from "../types.ts";

/** The folder of the per-set files, beside the sound tables. */
export const CENSUS_SETS_DIR = join(dirname(fileURLToPath(import.meta.url)), "..", "census");
/** A set's file is `<set>.json5`. */
const CENSUS_SET_FILE = ".json5";
/** A catalog id is `<set>-<number or token name>`. */
const SET_END = "-";
/** The keys a set's file holds, every one of them. */
const CENSUS_SET_KEYS = ["ranges", "castOnly", "castOnlyDespiteWords", "silentHooks"] as const;

export type CensusSet = {
  /** What its cards' catalog ids start with, and its file's name. */
  set: string;
  /** R5188001: ranges of catalog ids, both ends included. */
  ranges: readonly (readonly [string, string])[];
  /** R5200000: the ranges' cards that sound on their cast alone. */
  castOnly: readonly string[];
  /** R5200000: `castOnly` cards whose text names a turn hook's moment or a Whenever, each with why. */
  castOnlyDespiteWords: Readonly<Record<string, string>>;
  /** R2783000: the hooks of a card that get no sound. */
  silentHooks: Readonly<Record<string, readonly CardHook[]>>;
};

/** The set a catalog id belongs to: what comes before its first `-`. */
export function setOf(id: string): string {
  const end = id.indexOf(SET_END);
  return end < 0 ? id : id.slice(0, end);
}

function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}

function isHook(value: string): value is CardHook {
  return (CARD_HOOK_NAMES as readonly string[]).includes(value);
}

/** One set's file, parsed. Throws on a key it does not know, a key it lacks or a value of the wrong shape. */
export function parseCensusSet(set: string, source: string): CensusSet {
  const file = `${set}${CENSUS_SET_FILE}`;
  const raw: unknown = JSON5.parse(source);
  if (!isRecord(raw)) throw new Error(`${file}: expected an object`);
  const known: readonly string[] = CENSUS_SET_KEYS;
  const unknown = Object.keys(raw).filter((key) => !known.includes(key));
  if (unknown.length > 0) throw new Error(`${file}: unknown keys ${unknown.join(", ")}`);
  const missing = known.filter((key) => !Object.hasOwn(raw, key));
  if (missing.length > 0) throw new Error(`${file}: lacks ${missing.join(", ")}`);

  const { castOnly, castOnlyDespiteWords, silentHooks } = raw;
  const ranges = Array.isArray(raw.ranges) ? raw.ranges : undefined;
  if (ranges === undefined) throw new Error(`${file}: ranges is not a list`);
  const pairs = ranges.map((range: unknown): readonly [string, string] => {
    if (!isStrings(range) || range.length !== 2) throw new Error(`${file}: a range is not [first, last]: ${JSON.stringify(range)}`);
    const [first = "", last = ""] = range;
    return [first, last];
  });
  if (!isStrings(castOnly)) throw new Error(`${file}: castOnly is not a list of ids`);
  if (!isRecord(castOnlyDespiteWords)) throw new Error(`${file}: castOnlyDespiteWords is not an object`);
  const reasons = Object.entries(castOnlyDespiteWords).map(([id, why]): [string, string] => {
    if (typeof why !== "string" || why.trim() === "") throw new Error(`${file}: castOnlyDespiteWords gives ${id} no reason`);
    return [id, why];
  });
  if (!isRecord(silentHooks)) throw new Error(`${file}: silentHooks is not an object`);
  const silent = Object.entries(silentHooks).map(([id, hooks]): [string, CardHook[]] => {
    if (!isStrings(hooks) || hooks.length === 0) throw new Error(`${file}: silentHooks gives ${id} no list of hooks`);
    const named = hooks.filter(isHook);
    if (named.length !== hooks.length) throw new Error(`${file}: silentHooks names no hook of a card for ${id}: ${hooks.join(", ")}`);
    return [id, named];
  });
  return { set, ranges: pairs, castOnly, castOnlyDespiteWords: Object.fromEntries(reasons), silentHooks: Object.fromEntries(silent) };
}

/** Every set's file in `dir`, by file name. Any other file there is an error: the folder holds nothing else. */
export function readCensusSets(dir: string = CENSUS_SETS_DIR): CensusSet[] {
  return readdirSync(dir)
    .sort()
    .map((file) => {
      if (!file.endsWith(CENSUS_SET_FILE)) throw new Error(`${dir}: ${file} is not a set's ${CENSUS_SET_FILE} file`);
      return parseCensusSet(file.slice(0, -CENSUS_SET_FILE.length), readFileSync(join(dir, file), "utf8"));
    });
}

/**
 * What is wrong between the sets' files and the catalog, a line each: a set of the catalog with no file (so
 * a new set cannot go uncounted unseen), a file for no set, and an id in a file that is another set's.
 */
export function censusSetFaults(sets: readonly CensusSet[], catalogIds: readonly string[]): string[] {
  const catalogSets = [...new Set(catalogIds.map(setOf))];
  const filed = new Set(sets.map(({ set }) => set));
  const faults = catalogSets.filter((set) => !filed.has(set)).map((set) => `${set}: no census/${set}${CENSUS_SET_FILE}`);
  for (const { set, ranges, castOnly, castOnlyDespiteWords, silentHooks } of sets) {
    const file = `${set}${CENSUS_SET_FILE}`;
    if (!catalogSets.includes(set)) faults.push(`${file}: no catalog id starts with ${set}${SET_END}`);
    const ids = [...ranges.flat(), ...castOnly, ...Object.keys(castOnlyDespiteWords), ...Object.keys(silentHooks)];
    for (const id of new Set(ids)) {
      if (setOf(id) !== set) faults.push(`${file}: ${id} belongs in ${setOf(id)}${CENSUS_SET_FILE}`);
    }
  }
  return faults;
}
