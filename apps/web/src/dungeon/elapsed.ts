// The dungeon run's elapsed-time clock (B24, B32, #6272): one formatter for the fight screen,
// the run-over screen and the run records, so a run past the hour reads the same everywhere.

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { formatNumber } from "../i18n/i18n.ts";

const SECONDS_PER_MINUTE = 60;
const MINUTES_PER_HOUR = 60;
const CLOCK_DIGITS = 2;

/** Elapsed milliseconds as whole seconds, floored and never below zero: "0:00", "1:05", "1:02:05" — M:SS below the hour, H:MM:SS past it. */
export function formatElapsedTime(elapsedMs: number): string {
  const totalSeconds = Math.max(0, Math.floor(elapsedMs / MS_PER_SECOND));
  const seconds = totalSeconds % SECONDS_PER_MINUTE;
  const totalMinutes = Math.floor(totalSeconds / SECONDS_PER_MINUTE);
  const minutes = totalMinutes % MINUTES_PER_HOUR;
  const hours = Math.floor(totalMinutes / MINUTES_PER_HOUR);
  const lead = (value: number): string => formatNumber(value, { useGrouping: false });
  const two = (value: number): string => formatNumber(value, { minimumIntegerDigits: CLOCK_DIGITS, useGrouping: false });
  const rest = `${hours > 0 ? two(minutes) : lead(minutes)}:${two(seconds)}`;
  return hours > 0 ? `${lead(hours)}:${rest}` : rest;
}
