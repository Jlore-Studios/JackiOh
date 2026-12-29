// R9987002: when a mode's day or week turns over, and how long is left, for the menus' lines that say so ("Resets in
// 8h 12m"). Presentation only (CLAUDE.md rule 7): the server and the run crate decide what day or week it is. The day
// is the UTC day (§17.10) and the week starts on Monday at 00:00 UTC (§16.1); `resetClock.test.ts` holds the week to
// the run crate's own `assaultWeekStart`.

import { useVisibleNow } from "./game/visibleNow.ts";
import { formatNumber } from "./i18n/i18n.ts";

/** Unit conversions, not configuration. */
const MS_PER_MINUTE = 60_000;
const MINUTES_PER_HOUR = 60;
const MINUTES_PER_DAY = 24 * MINUTES_PER_HOUR;
const MS_PER_DAY = MINUTES_PER_DAY * MS_PER_MINUTE;
const DAYS_PER_WEEK = 7;
/** `Date.getUTCDay()` of a Monday. */
const MONDAY = 1;
const MINUTE_DIGITS = 2;

/** How often a line is drawn again: it names minutes, so a quarter of one never leaves it wrong for long. */
export const RESET_REDRAW_MS = 15_000;

/** The next UTC midnight after `now`, in epoch ms: the daily puzzles' and today's deal's reset. */
export function nextUtcDay(now: number): number {
  return (Math.floor(now / MS_PER_DAY) + 1) * MS_PER_DAY;
}

/** The next Monday 00:00 UTC after `now`, in epoch ms: The Tower's reset. */
export function nextUtcWeek(now: number): number {
  const sinceMonday = (new Date(now).getUTCDay() - MONDAY + DAYS_PER_WEEK) % DAYS_PER_WEEK;
  return nextUtcDay(now) + (DAYS_PER_WEEK - 1 - sinceMonday) * MS_PER_DAY;
}

/** "8h", in the reader's language and digits. The units are `Intl`'s and no template's: one as short as "{hours}h" would match a card's own words (R711000). */
function unit(value: number, name: "day" | "hour" | "minute", digits = 1): string {
  return formatNumber(value, { style: "unit", unit: name, unitDisplay: "narrow", minimumIntegerDigits: digits });
}

/** A time left in its two largest units: "6d 8h", "8h 05m", "12m". It rounds up, so it never says "0m". */
export function timeLeftShort(ms: number): string {
  const minutes = Math.max(1, Math.ceil(ms / MS_PER_MINUTE));
  if (minutes >= MINUTES_PER_DAY) {
    return `${unit(Math.floor(minutes / MINUTES_PER_DAY), "day")} ${unit(Math.floor((minutes % MINUTES_PER_DAY) / MINUTES_PER_HOUR), "hour")}`;
  }
  if (minutes >= MINUTES_PER_HOUR) {
    return `${unit(Math.floor(minutes / MINUTES_PER_HOUR), "hour")} ${unit(minutes % MINUTES_PER_HOUR, "minute", MINUTE_DIGITS)}`;
  }
  return unit(minutes, "minute");
}

/** What turns over: the UTC day, or The Tower's week. */
export type ResetPeriod = "day" | "week";

/** How long until `period` turns over, followed live while the tab is visible; past the turn it counts to the next. */
export function useTimeToReset(period: ResetPeriod): string {
  const now = useVisibleNow(RESET_REDRAW_MS);
  return timeLeftShort((period === "day" ? nextUtcDay(now) : nextUtcWeek(now)) - now);
}
