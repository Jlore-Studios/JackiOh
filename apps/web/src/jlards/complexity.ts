// The complexity levels of Jlore Jlards (§19.9, R10807001) as the client says them, and the one this device picked last.
// What a level plays with is the engine's row (`JLARDS_LEVELS`), and in a game the view's own fields say it: nothing here
// decides a rule (CLAUDE.md rules 7 and 9).

import { JLARDS_COMPLEXITY_DEFAULT, JLARDS_LEVELS } from "@jackioh/engine/config";

import { formatNumber, t } from "../i18n/i18n.ts";
import { getStored, setStored } from "../net/storage.ts";
import type { LevelRules } from "../wire/generated/LevelRules.ts";

export const COMPLEXITY_KEY = "jackioh.jlards.complexity";

export const COMPLEXITIES: readonly number[] = JLARDS_LEVELS.map((rules) => rules.complexity);

/** The level a new player is pointed to. */
export const FIRST_COMPLEXITY = Math.min(...COMPLEXITIES);

/** What each level adds to the one below it, in the levels' order. */
const ADDS: readonly string[] = [
  "Units and Spells, Valor to gain and steal, and every way to build your deck.",
  "Adds Traps, Field Spells, Glory rewards and more keywords.",
  "Adds Radiant copies, and the cards that need them.",
  "Adds Invoke, the Prophet Shop and everything else.",
];

export function isComplexity(value: unknown): value is number {
  return typeof value === "number" && COMPLEXITIES.includes(value);
}

/** A level as a link, a select or storage writes it; null for anything else. */
export function complexityOfText(text: string | null): number | null {
  return COMPLEXITIES.find((complexity) => String(complexity) === text) ?? null;
}

export function levelRules(complexity: number): LevelRules {
  const found = JLARDS_LEVELS.find((rules) => rules.complexity === complexity) ?? JLARDS_LEVELS.at(-1);
  if (found === undefined) throw new Error("the engine lists no complexity level");
  return found;
}

export function complexityName(complexity: number): string {
  return t("Level {level}", { level: formatNumber(complexity) });
}

export function complexityAdds(complexity: number): string {
  return t(ADDS[COMPLEXITIES.indexOf(complexity)] ?? "");
}

export function readComplexity(): number {
  return complexityOfText(getStored(COMPLEXITY_KEY)) ?? JLARDS_COMPLEXITY_DEFAULT;
}

export function writeComplexity(complexity: number): void {
  // Remembering the pick is a convenience; a refusal costs nothing.
  setStored(COMPLEXITY_KEY, String(complexity));
}

/** What a request or a saved game says of its level: nothing for the whole mode, as before there were levels. */
export function complexityField(complexity: number): { complexity?: number } {
  return complexity === JLARDS_COMPLEXITY_DEFAULT ? {} : { complexity };
}
