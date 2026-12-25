// The Daily screen's list, in the order it is shown (#3727). Pure: the server's answer and a time in, words and
// order out. Rule 7: who holds the move and its deadline are the server's; the numbers are the module's (rule 9).

import { formatNumber, t } from "../i18n/i18n.ts";
import { daysPerMoveWord, daysWord } from "../game/countWords.ts";
import type { DailyGameSummary, DailyInvite, DailyList } from "../net/daily.ts";
import { dailyConstants } from "../wasm/index.ts";

export type DailySections = {
  /** Least time left first. */
  yourMove: readonly DailyGameSummary[];
  /** Least time left first. */
  theirMove: readonly DailyGameSummary[];
  /** Oldest first. */
  incoming: readonly DailyInvite[];
  /** Oldest first. */
  outgoing: readonly DailyInvite[];
  /** Oldest first. */
  seeks: readonly DailyInvite[];
  /** Newest first. */
  finished: readonly DailyGameSummary[];
};

const NONE: readonly never[] = Object.freeze([]);

function listOf<T>(value: unknown): readonly T[] {
  return Array.isArray(value) ? (value as T[]) : NONE;
}

/** The soonest first, a game with none after every one that has one. */
function byDeadline(a: DailyGameSummary, b: DailyGameSummary): number {
  const left = a.deadline ?? Number.POSITIVE_INFINITY;
  const right = b.deadline ?? Number.POSITIVE_INFINITY;
  return left === right ? a.createdAt - b.createdAt : left - right;
}

function byCreated(a: DailyInvite, b: DailyInvite): number {
  return a.createdAt - b.createdAt;
}

/** An invite past its time is gone, though the server has not yet said so. */
export function dailySections(list: DailyList, now: number): DailySections {
  const games = listOf<DailyGameSummary>(list.games);
  const open = (invite: DailyInvite): boolean => invite.expiresAt > now;
  const challenges = (list as { challenges?: { incoming?: unknown; outgoing?: unknown } }).challenges;
  return {
    yourMove: games.filter((game) => !game.over && game.hasMove).sort(byDeadline),
    theirMove: games.filter((game) => !game.over && !game.hasMove).sort(byDeadline),
    incoming: listOf<DailyInvite>(challenges?.incoming).filter(open).sort(byCreated),
    outgoing: listOf<DailyInvite>(challenges?.outgoing).filter(open).sort(byCreated),
    seeks: listOf<DailyInvite>(list.seeks).filter(open).sort(byCreated),
    finished: games
      .filter((game) => game.over)
      .sort((a, b) => (b.endedAt ?? b.createdAt) - (a.endedAt ?? a.createdAt)),
  };
}

/** "1d 4h left", "5h left", "Under 1h left", "Out of time". */
export function timeLeftText(ms: number): string {
  const { MS_PER_DAY, MS_PER_HOUR } = dailyConstants();
  if (ms <= 0) return t("Out of time");
  if (ms < MS_PER_HOUR) return t("Under {hours} h left", { hours: formatNumber(1) });
  const days = Math.floor(ms / MS_PER_DAY);
  const hours = Math.floor((ms % MS_PER_DAY) / MS_PER_HOUR);
  return days === 0 ? t("{hours} h left", { hours: formatNumber(hours) }) : t("{days} d {hours} h left", { days: formatNumber(days), hours: formatNumber(hours) });
}

/** "Your move · 1d 4h left", for the clock pill, the Daily list's row and the inbox's (#9059: here, so the inbox pulls in no board). */
export function moveLine(mine: boolean, left: number): string {
  return t(mine ? "Your move · {left}" : "Their move · {left}", { left: timeLeftText(left) });
}

/** Under `DAILY_URGENT_HOURS`. */
export function isUrgent(ms: number): boolean {
  const { DAILY_URGENT_HOURS, MS_PER_HOUR } = dailyConstants();
  return ms < DAILY_URGENT_HOURS * MS_PER_HOUR;
}

/** "1 day", "3 days". */
export function perMoveText(days: number): string {
  return daysWord(days);
}

/** "1 day per move". */
export function perMoveRowText(days: number): string {
  return daysPerMoveWord(days);
}

/** Anything not a count reads as none. */
export function dailyWaitingOf(value: unknown): number {
  return typeof value === "number" && Number.isInteger(value) && value > 0 ? value : 0;
}

/** "Your move (3)", as the live board's says "Your turn". */
export function yourMoveTitle(count: number): string {
  return t("Your move ({count})", { count: formatNumber(count) });
}
