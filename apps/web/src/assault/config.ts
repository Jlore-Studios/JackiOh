// The Infinite Assault screen's client numbers (rule 9); the mode's own come from `assaultConstants()`.

/** IA7: on since the release (#4597). */
export let ASSAULT_OPEN = true;

export function setAssaultOpenForTests(open: boolean): void {
  ASSAULT_OPEN = open;
}

/** The open attempt's `AssaultFile` and part D's kept fight. */
export const ASSAULT_ATTEMPT_KEY = "jackioh.assault.attempt";
/** R4733000: kept beside the attempt until applied. */
export const ASSAULT_HELD_KEY = "jackioh.assault.held";
export const ASSAULT_RECORDS_KEY = "jackioh.assault.records";
/** Another version reads as nothing stored. */
export const ASSAULT_STORAGE_VERSION = 1;
export const ASSAULT_DATE_FORMAT = "YYYY-MM-DD";
export const ASSAULT_FIRST_LEVEL = 1;
export const ASSAULT_FIRST_ATTEMPT = 1;
export const ASSAULT_ATTEMPT_STEP = 1;
export const ASSAULT_COMMANDER_CARDS_SHOWN = 2;

/** UTC countdown units (the clock's two-digit fields are `auth/cooldown.ts`'s `CLOCK_DIGITS`). */
export const ASSAULT_SECONDS_PER_MINUTE = 60;
export const ASSAULT_MINUTES_PER_HOUR = 60;
export const ASSAULT_HOURS_PER_DAY = 24;
/** R9498000: the days from a week's Monday to the next one. */
export const ASSAULT_DAYS_PER_WEEK = 7;
export const ASSAULT_MILLISECONDS_PER_SECOND = 1000;

export const ASSAULT_RARITIES = ["Common", "Rare", "Epic", "Legendary", "Mythic"] as const;
