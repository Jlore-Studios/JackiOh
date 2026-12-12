// The run's seed (DR2, B15): the day's, a random one or one typed. Its letters are `crates/run`'s.

import { runSeed } from "../wasm/index.ts";
import { DUNGEON_DATE_FORMAT } from "./config.ts";

/** DR2: the UTC day, so everyone is dealt the same daily run whatever their clock's zone. */
export function todayDate(now: Date = new Date()): string {
  return now.toISOString().slice(0, DUNGEON_DATE_FORMAT.length);
}

/** DR2 */
export function seedLength(): number {
  return runSeed("length").length;
}

/** B15 */
export function isTypedSeed(text: string): boolean {
  return /^[A-Z]+$/u.test(text) && text.length === seedLength();
}

/** DR2 */
export function randomSeed(): string {
  return runSeed(String(Math.random()));
}
