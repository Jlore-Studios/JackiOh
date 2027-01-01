// The one singular/plural rule for "N card(s)" (#7903): the deck workshop's counts and the result screen's
// "Their hand" both read it. A leaf: it imports only `i18n` and the unit constants, so the game bundle
// never pulls the workshop (and `@jackioh/validator` with it).
//
// Each shape keeps its own literal keys, the dot included, so a language that orders the words otherwise
// translates the whole phrase (`zh-CN.json`); the dot is never joined on outside `t()`.

import { formatNumber, reworded, t } from "../i18n/i18n.ts";
import { SECONDS_DIGITS, SECONDS_PER_MINUTE } from "./clockConstants.ts";

/** "1 card", "12 cards" (`dot`: "· 1 card", "· 12 cards"), the number in the reader's digits. The language is read at call time. */
export function cardsWord(count: number, opts?: { dot?: boolean }): string {
  const n = { count: formatNumber(count) };
  if (opts?.dot === true) return count === 1 ? t("· {count} card", n) : t("· {count} cards", n);
  return count === 1 ? t("{count} card", n) : t("{count} cards", n);
}

export function decksWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("{count} deck", n) : t("{count} decks", n);
}

export function usesLeftWord(usesLeft: number): string {
  const n = { count: formatNumber(usesLeft) };
  return usesLeft === 1 ? t("{count} use left this turn", n) : t("{count} uses left this turn", n);
}

/** A Battlegrounds hero power's remaining uses (#9963): "1 use left", "2 uses left". */
export function powerUsesLeftWord(usesLeft: number): string {
  const n = { count: formatNumber(usesLeft) };
  return usesLeft === 1 ? t("{count} use left", n) : t("{count} uses left", n);
}

export function cooldownTurnsWord(turns: number): string {
  const n = { count: formatNumber(turns) };
  return turns === 1 ? t("cooling down: {count} more turn", n) : t("cooling down: {count} more turns", n);
}

export function turnEndsWord(side: "you" | "opponent", seconds: number): string {
  const n = { count: formatNumber(seconds) };
  if (side === "you") {
    return seconds === 1 ? t("Your turn ends in {count} second", n) : t("Your turn ends in {count} seconds", n);
  }
  return seconds === 1 ? t("Opponent's turn ends in {count} second", n) : t("Opponent's turn ends in {count} seconds", n);
}

export function reconnectGraceWord(side: "you" | "opponent", seconds: number): string {
  const n = { count: formatNumber(seconds) };
  if (side === "you") {
    return seconds === 1
      ? t("You're reconnecting, {count} second left", n)
      : t("You're reconnecting, {count} seconds left", n);
  }
  return seconds === 1
    ? t("Opponent reconnecting, {count} second left", n)
    : t("Opponent reconnecting, {count} seconds left", n);
}

export function pileLabelWord(title: string, count: number, order: string | undefined): string {
  const shown = formatNumber(count);
  if (order === undefined) {
    return count === 1 ? t("{title}: {count} card. Show them", { title, count: shown }) : t("{title}: {count} cards. Show them", { title, count: shown });
  }
  const lower = reworded(order, (own, locale) => own.toLocaleLowerCase(locale));
  return count === 1
    ? t("{title}: {count} card, {order}. Show them", { title, count: shown, order: lower })
    : t("{title}: {count} cards, {order}. Show them", { title, count: shown, order: lower });
}

export function pileCountWord(title: string, count: number): string {
  const n = { title, count: formatNumber(count) };
  return count === 1 ? t("{title}: {count} card", n) : t("{title}: {count} cards", n);
}

export function tradesLeftWord(left: number): string {
  const n = { left: formatNumber(left) };
  return left === 1 ? t("{left} Trade left", n) : t("{left} Trades left", n);
}

export function activeModifiersWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("{count} active modifier", n) : t("{count} active modifiers", n);
}

export function moreEffectsWord(hidden: number): string {
  const n = { count: formatNumber(hidden) };
  return hidden === 1 ? t("{count} more effect", n) : t("{count} more effects", n);
}

export function plagueCounterWord(tokens: number, where: string | null): string {
  const n = formatNumber(tokens);
  if (where === null) return tokens === 1 ? t("Spend {n} Plague Counter", { n }) : t("Spend {n} Plague Counters", { n });
  return tokens === 1
    ? t("Spend {n} Plague Counter ({where})", { n, where })
    : t("Spend {n} Plague Counters ({where})", { n, where });
}

export function changedCardsWord(count: number, version: string): string {
  const n = { count: formatNumber(count), version };
  return count === 1 ? t("{count} card changed in {version}", n) : t("{count} cards changed in {version}", n);
}

export function conflictCardsWord(count: number, names: string): string {
  const n = { count: formatNumber(count), names };
  return count === 1
    ? t("{count} card here is also in {names}. They stay until you take them out.", n)
    : t("{count} cards here are also in {names}. They stay until you take them out.", n);
}

export function extraCopiesWord(count: number, max: number, names: string): string {
  const n = { count: formatNumber(count), max: formatNumber(max), names };
  return count === 1
    ? t("Left out {count} extra copy (a deck holds {max} of each card): {names}.", n)
    : t("Left out {count} extra copies (a deck holds {max} of each card): {names}.", n);
}

export function keepCardsWord(keep: number): string {
  const n = { count: formatNumber(keep) };
  return keep === 1 ? t("Keep {count} card", n) : t("Keep {count} cards", n);
}

export function recordGamesWord(games: number): string {
  const n = { n: formatNumber(games) };
  return games === 1 ? t("{n} game", n) : t("{n} games", n);
}

export function familiarGamesWord(n: number, total: number): string {
  const at = { n: formatNumber(n), m: formatNumber(total) };
  return total === 1 ? t("in {n} of your {m} game", at) : t("in {n} of your {m} games", at);
}

export function differentCardsWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} different card played", n) : t("{n} different cards played", n);
}

export function enemiesDownWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("took down {n} enemy", n) : t("took down {n} enemies", n);
}

export function enemiesFrozenWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("froze {n} enemy", n) : t("froze {n} enemies", n);
}

export function enemiesShatteredWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("shattered {n} frozen enemy", n) : t("shattered {n} frozen enemies", n);
}

export function playsColdWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("stopped {n} play cold", n) : t("stopped {n} plays cold", n);
}

export function starshipsWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("flew in {n} launched Starship", n) : t("flew in {n} launched Starships", n);
}

export function streakWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("best streak: {n} win", n) : t("best streak: {n} wins", n);
}

export function marathonWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("longest game: {n} turn", n) : t("longest game: {n} turns", n);
}

export function medianTurnsWord(turns: number): string {
  const n = { turns: formatNumber(turns) };
  return turns === 1 ? t("Median {turns} turn", n) : t("Median {turns} turns", n);
}

export function changesWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} change", n) : t("{n} changes", n);
}

export function patchGamesWord(games: number): string {
  const n = { games: formatNumber(games) };
  return games === 1 ? t("{games} game", n) : t("{games} games", n);
}

export function parenGamesWord(games: number): string {
  const n = { games: formatNumber(games) };
  return games === 1 ? t("({games} game)", n) : t("({games} games)", n);
}

export function acrossPatchesWord(patches: number): string {
  const n = { n: formatNumber(patches) };
  return patches === 1 ? t("across {n} patch", n) : t("across {n} patches", n);
}

export function daysWord(days: number): string {
  const n = { count: formatNumber(days) };
  return days === 1 ? t("{count} day", n) : t("{count} days", n);
}

/** A countdown of more than a day: its whole days, then the rest as a clock ("6 days, 23:59:59"). */
export function daysAndTimeWord(days: number, time: string): string {
  const n = { count: formatNumber(days), time };
  return days === 1 ? t("{count} day, {time}", n) : t("{count} days, {time}", n);
}

/** #8362: the rated games a leaderboard still waits for. */
export function moreRatedPuzzlesWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("Play {count} more rated puzzle to be listed.", n) : t("Play {count} more rated puzzles to be listed.", n);
}

export function moreRatedBattlesWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("Play {count} more rated battle to be listed.", n) : t("Play {count} more rated battles to be listed.", n);
}

/** A Battlegrounds puzzle replay's result line (§18.15): "Winner: … · 1 attack · …", else "… attacks …". */
export function puzzleWinnerWord(winner: string, attacks: number, hash: string): string {
  const n = { winner, attacks: formatNumber(attacks), hash };
  return attacks === 1
    ? t("Winner: {winner} · {attacks} attack · {hash}.", n)
    : t("Winner: {winner} · {attacks} attacks · {hash}.", n);
}

export function daysPerMoveWord(days: number): string {
  const n = { count: formatNumber(days) };
  return days === 1 ? t("{count} day per move", n) : t("{count} days per move", n);
}

export function boostsWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("{count} boost", n) : t("{count} boosts", n);
}

export function assaultAttemptsWord(date: string, best: number, attempts: number): string {
  const n = { date, best: formatNumber(best), attempts: formatNumber(attempts) };
  return attempts === 1
    ? t("{date} · Best level {best} · {attempts} attempt", n)
    : t("{date} · Best level {best} · {attempts} attempts", n);
}

export function pipsWord(pips: number): string {
  const n = { n: formatNumber(pips) };
  return pips === 1 ? t("{n} pip", n) : t("{n} pips", n);
}

export function turnsWord(turns: number): string {
  const n = { turns: formatNumber(turns) };
  return turns === 1 ? t("{turns} turn", n) : t("{turns} turns", n);
}

export function linesWord(lines: number): string {
  return lines === 1 ? t("{lines} line", { lines }) : t("{lines} lines", { lines });
}

export function pointsWord(points: number | string): string {
  return points === 1 ? t("{points} pt", { points }) : t("{points} pts", { points });
}

export function codeLinesWord(loc: number): string {
  const n = { n: formatNumber(loc) };
  return loc === 1 ? t("{n} line of code", n) : t("{n} lines of code", n);
}

export function patchCountWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} patch", n) : t("{n} patches", n);
}

export function snapshotCountWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} snapshot", n) : t("{n} snapshots", n);
}

export function copyNameWord(base: string, number: number): string {
  return number === 1 ? t("{name} (copy)", { name: base }) : t("{name} (copy {number})", { name: base, number });
}

export function assaultTurnsWord(turns: number): string {
  const n = { turns: formatNumber(turns) };
  return turns === 1
    ? t("You cleared this week's Infinite Assault in {turns} turn.", n)
    : t("You cleared this week's Infinite Assault in {turns} turns.", n);
}

export function copiesWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1
    ? t("Collect {count} copy of this card to buy its looks", n)
    : t("Collect {count} copies of this card to buy its looks", n);
}

export function handCardsWord(hand: number): string {
  const n = { count: formatNumber(hand) };
  return hand === 1 ? t("{count} card in hand", n) : t("{count} cards in hand", n);
}

export function readyBackWord(back: number): string {
  const n = { count: formatNumber(back) };
  return back === 1
    ? t("You're ready. {count} card goes back and is redrawn once your opponent is ready too.", n)
    : t("You're ready. {count} cards go back and are redrawn once your opponent is ready too.", n);
}

/** The pick budget's running total ("(0) of (5) spent"), both numbers in the reader's digits. */
export function budgetWord(spent: number, limit: number): string {
  return t("({spent}) of ({limit}) spent", { spent: formatNumber(spent), limit: formatNumber(limit) });
}

export function placementPlayersWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1
    ? t("{n} player is still playing placements.", n)
    : t("{n} players are still playing placements.", n);
}

export function recentGamesWord(games: number): string {
  const n = { count: formatNumber(games) };
  return games === 1 ? t("{count} game played in the last hour", n) : t("{count} games played in the last hour", n);
}

export function yourMoveWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("Your move in {count} game", n) : t("Your move in {count} games", n);
}

export function outputsHiddenWord(hidden: number): string {
  const n = { count: formatNumber(hidden) };
  return hidden === 1
    ? t("{count} output hidden: not enough games", n)
    : t("{count} outputs hidden: not enough games", n);
}

export function outcomesHiddenWord(hidden: number): string {
  const n = { count: formatNumber(hidden) };
  return hidden === 1
    ? t("{count} outcome from another edition hidden", n)
    : t("{count} outcomes from other editions hidden", n);
}

/** R8850001: the outcomes of a number of coins the card rarely flips. */
export function rareCoinsHiddenWord(hidden: number): string {
  const n = { count: formatNumber(hidden) };
  return hidden === 1
    ? t("{count} outcome of a rare number of coins hidden", n)
    : t("{count} outcomes of a rare number of coins hidden", n);
}

/**
 * Whole seconds as minutes and two-digit seconds ("1:05"), each in the reader's digits (#6844, #6958).
 * The callers keep their own millisecond rounding (floor, ceil, round); negative counts as zero.
 */
export function minuteSecondText(wholeSeconds: number): string {
  const total = Math.max(0, Math.floor(wholeSeconds));
  const minutes = Math.floor(total / SECONDS_PER_MINUTE);
  const seconds = total % SECONDS_PER_MINUTE;
  return `${formatNumber(minutes, { useGrouping: false })}:${formatNumber(seconds, { minimumIntegerDigits: SECONDS_DIGITS, useGrouping: false })}`;
}

/** R9987000: how many friends could take a challenge now, for the Play hub's Challenge a friend. */
export function friendsOnlineWord(count: number): string {
  if (count === 0) return t("No friends online");
  const n = { count: formatNumber(count) };
  return count === 1 ? t("{count} friend online", n) : t("{count} friends online", n);
}
