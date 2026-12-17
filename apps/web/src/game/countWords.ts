// The one singular/plural rule for "N card(s)" (#7903): the deck workshop's counts and the result screen's
// "Their hand" both read it. A leaf: it imports only `i18n`, so the game bundle never pulls the workshop
// (and `@jackioh/validator` with it).
//
// Each shape keeps its own literal keys, the dot included, so a language that orders the words otherwise
// translates the whole phrase (`zh-CN.json`); the dot is never joined on outside `t()`.
//
// Every other count phrase in the client reads one of the helpers below (#7931): a screen never hand-writes
// its own `count === 1 ? t(singular) : t(plural)` pair, and `writing.test.ts` fails such a pair outside this
// module (and `connectionWords.ts`, unified earlier). A new count word adds a helper here; the rendered
// English and Chinese sentences stay byte-identical, as the parity tests prove.

import { formatNumber, t } from "../i18n/i18n.ts";

/** "1 card", "12 cards" (`dot`: "· 1 card", "· 12 cards"), the number in the reader's digits. The language is read at call time. */
export function cardsWord(count: number, opts?: { dot?: boolean }): string {
  const n = { count: formatNumber(count) };
  if (opts?.dot === true) return count === 1 ? t("· {count} card", n) : t("· {count} cards", n);
  return count === 1 ? t("{count} card", n) : t("{count} cards", n);
}

/** "1 deck", "3 decks" (the trio import preview). */
export function decksWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("{count} deck", n) : t("{count} decks", n);
}

/** "1 use left this turn", "2 uses left this turn" (an ability's uses). */
export function usesLeftWord(usesLeft: number): string {
  const n = { count: formatNumber(usesLeft) };
  return usesLeft === 1 ? t("{count} use left this turn", n) : t("{count} uses left this turn", n);
}

/** "cooling down: 1 more turn", "cooling down: 3 more turns" (a cooling-down ability). */
export function cooldownTurnsWord(turns: number): string {
  const n = { count: formatNumber(turns) };
  return turns === 1 ? t("cooling down: {count} more turn", n) : t("cooling down: {count} more turns", n);
}

/** "Your turn ends in 1 second", "Their turn ends in 2 seconds" (the turn clock's final stretch). */
export function turnEndsWord(side: "you" | "opponent", seconds: number): string {
  const n = { count: formatNumber(seconds) };
  if (side === "you") {
    return seconds === 1 ? t("Your turn ends in {count} second", n) : t("Your turn ends in {count} seconds", n);
  }
  return seconds === 1 ? t("Their turn ends in {count} second", n) : t("Their turn ends in {count} seconds", n);
}

/** "You are reconnecting, 1 second left", "Opponent reconnecting, 2 seconds left" (the disconnect grace). */
export function reconnectGraceWord(side: "you" | "opponent", seconds: number): string {
  const n = { count: formatNumber(seconds) };
  if (side === "you") {
    return seconds === 1
      ? t("You are reconnecting, {count} second left", n)
      : t("You are reconnecting, {count} seconds left", n);
  }
  return seconds === 1
    ? t("Opponent reconnecting, {count} second left", n)
    : t("Opponent reconnecting, {count} seconds left", n);
}

/** A browsable pile's accessible name: "Your graveyard: 2 cards. Show them", with its order noted. */
export function pileLabelWord(title: string, count: number, order: string | undefined): string {
  const shown = formatNumber(count);
  if (order === undefined) {
    return count === 1 ? t("{title}: {count} card. Show them", { title, count: shown }) : t("{title}: {count} cards. Show them", { title, count: shown });
  }
  const lower = order.toLowerCase();
  return count === 1
    ? t("{title}: {count} card, {order}. Show them", { title, count: shown, order: lower })
    : t("{title}: {count} cards, {order}. Show them", { title, count: shown, order: lower });
}

/** A pile's tap bubble words: "Your graveyard: 2 cards", with its Fatigue line joined by the caller. */
export function pileCountWord(title: string, count: number): string {
  const n = { title, count: formatNumber(count) };
  return count === 1 ? t("{title}: {count} card", n) : t("{title}: {count} cards", n);
}

/** "1 Trade left", "2 Trades left" (the co-op trade control). */
export function tradesLeftWord(left: number): string {
  const n = { left: formatNumber(left) };
  return left === 1 ? t("{left} Trade left", n) : t("{left} Trades left", n);
}

/** "1 active modifier", "2 active modifiers" (the modifier list's chip). */
export function activeModifiersWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("{count} active modifier", n) : t("{count} active modifiers", n);
}

/** "1 more effect", "2 more effects" (the hero tray's overflow chip; #7931: the singular was missing). */
export function moreEffectsWord(hidden: number): string {
  const n = { count: formatNumber(hidden) };
  return hidden === 1 ? t("{count} more effect", n) : t("{count} more effects", n);
}

/** "Spend 1 Plague Counter", "Spend 2 Plague Counters (Graveyard)" (the Plague spend line). */
export function plagueCounterWord(tokens: number, where: string | null): string {
  const n = formatNumber(tokens);
  if (where === null) return tokens === 1 ? t("Spend {n} Plague Counter", { n }) : t("Spend {n} Plague Counters", { n });
  return tokens === 1
    ? t("Spend {n} Plague Counter ({where})", { n, where })
    : t("Spend {n} Plague Counters ({where})", { n, where });
}

/** "1 card changed in v0.5.8", "2 cards changed in v0.5.8" (the deck patch badge). */
export function changedCardsWord(count: number, version: string): string {
  const n = { count: formatNumber(count), version };
  return count === 1 ? t("{count} card changed in {version}", n) : t("{count} cards changed in {version}", n);
}

/** "1 card here is also in Aggro. They stay until you take them out." (the deck editor's conflicts). */
export function conflictCardsWord(count: number, names: string): string {
  const n = { count: formatNumber(count), names };
  return count === 1
    ? t("{count} card here is also in {names}. They stay until you take them out.", n)
    : t("{count} cards here are also in {names}. They stay until you take them out.", n);
}

/** "Left out 1 extra copy (a deck holds 3 of each card): ...", "Left out 2 extra copies ..." (the import panel). */
export function extraCopiesWord(count: number, max: number, names: string): string {
  const n = { count: formatNumber(count), max: formatNumber(max), names };
  return count === 1
    ? t("Left out {count} extra copy (a deck holds {max} of each card): {names}.", n)
    : t("Left out {count} extra copies (a deck holds {max} of each card): {names}.", n);
}

/** "Keep 1 card", "Keep 3 cards" (the dungeon pack's title). */
export function keepCardsWord(keep: number): string {
  const n = { count: formatNumber(keep) };
  return keep === 1 ? t("Keep {count} card", n) : t("Keep {count} cards", n);
}

/** "1 game", "12 games" (the showcase's record line). */
export function recordGamesWord(games: number): string {
  const n = { n: formatNumber(games) };
  return games === 1 ? t("{n} game", n) : t("{n} games", n);
}

/** "in 1 of your 1 game", "in 3 of your 12 games" (the showcase's familiar face; the total decides). */
export function familiarGamesWord(n: number, total: number): string {
  const at = { n: formatNumber(n), m: formatNumber(total) };
  return total === 1 ? t("in {n} of your {m} game", at) : t("in {n} of your {m} games", at);
}

/** "1 different card played", "4 different cards played" (the showcase's explorer). */
export function differentCardsWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} different card played", n) : t("{n} different cards played", n);
}

/** "took down 1 enemy", "took down 12 enemies" (the showcase's executioner). */
export function enemiesDownWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("took down {n} enemy", n) : t("took down {n} enemies", n);
}

/** "froze 1 enemy", "froze 6 enemies" (the showcase's cold snap). */
export function enemiesFrozenWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("froze {n} enemy", n) : t("froze {n} enemies", n);
}

/** "shattered 1 frozen enemy", "shattered 3 frozen enemies" (the showcase's shatter). */
export function enemiesShatteredWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("shattered {n} frozen enemy", n) : t("shattered {n} frozen enemies", n);
}

/** "stopped 1 play cold", "stopped 4 plays cold" (the showcase's nope). */
export function playsColdWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("stopped {n} play cold", n) : t("stopped {n} plays cold", n);
}

/** "flew in 1 launched Starship", "flew in 3 launched Starships" (the showcase's liftoff). */
export function starshipsWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("flew in {n} launched Starship", n) : t("flew in {n} launched Starships", n);
}

/** "best streak: 1 win", "best streak: 5 wins" (the showcase's hot streak). */
export function streakWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("best streak: {n} win", n) : t("best streak: {n} wins", n);
}

/** "longest game: 1 turn", "longest game: 20 turns" (the showcase's marathon). */
export function marathonWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("longest game: {n} turn", n) : t("longest game: {n} turns", n);
}

/** "Median 4 turns", "Median 1 turn" (the game figures). */
export function medianTurnsWord(turns: number): string {
  const n = { turns: formatNumber(turns) };
  return turns === 1 ? t("Median {turns} turn", n) : t("Median {turns} turns", n);
}

/** "1 change", "4 changes" (the hall of fame's per-version count). */
export function changesWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} change", n) : t("{n} changes", n);
}

/** "1 game", "12 games" (a patch window's game label). */
export function patchGamesWord(games: number): string {
  const n = { games: formatNumber(games) };
  return games === 1 ? t("{games} game", n) : t("{games} games", n);
}

/** "(1 game)", "(12 games)" (a drill-down row's game count). */
export function parenGamesWord(games: number): string {
  const n = { games: formatNumber(games) };
  return games === 1 ? t("({games} game)", n) : t("({games} games)", n);
}

/** "across 1 patch", "across 4 patches" (a running row's patch span). */
export function acrossPatchesWord(patches: number): string {
  const n = { n: formatNumber(patches) };
  return patches === 1 ? t("across {n} patch", n) : t("across {n} patches", n);
}

/** "1 day", "3 days" (the daily wait). */
export function daysWord(days: number): string {
  const n = { count: formatNumber(days) };
  return days === 1 ? t("{count} day", n) : t("{count} days", n);
}

/** "1 day per move", "3 days per move" (the daily wait's row). */
export function daysPerMoveWord(days: number): string {
  const n = { count: formatNumber(days) };
  return days === 1 ? t("{count} day per move", n) : t("{count} days per move", n);
}

/** "1 boost", "3 boosts" (the assault's strength line). */
export function boostsWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("{count} boost", n) : t("{count} boosts", n);
}

/** "2026-10-10 · Best level 4 · 1 attempt", "... · 3 attempts" (the assault's history). */
export function assaultAttemptsWord(date: string, best: number, attempts: number): string {
  const n = { date, best: formatNumber(best), attempts: formatNumber(attempts) };
  return attempts === 1
    ? t("{date} · Best level {best} · {attempts} attempt", n)
    : t("{date} · Best level {best} · {attempts} attempts", n);
}

/** "Aggro: 30 cards", "Aggro: 1 card" (the assault deck picker's label). */
export function deckCardsWord(name: string, count: number): string {
  const n = { name, count: formatNumber(count) };
  return count === 1 ? t("{name}: {count} card", n) : t("{name}: {count} cards", n);
}

/** "1 pip", "2 pips" (the leaderboard's rank pips). */
export function pipsWord(pips: number): string {
  const n = { n: formatNumber(pips) };
  return pips === 1 ? t("{n} pip", n) : t("{n} pips", n);
}

/** "1 turn", "12 turns" (a replay's length). */
export function turnsWord(turns: number): string {
  const n = { turns: formatNumber(turns) };
  return turns === 1 ? t("{turns} turn", n) : t("{turns} turns", n);
}

/** "1 line", "40 lines" (the craft editor's recipe cost; passed through as drawn today). */
export function linesWord(lines: number): string {
  return lines === 1 ? t("{lines} line", { lines }) : t("{lines} lines", { lines });
}

/** "1 pt", "5 pts" (the craft editor's prices; a "3+2×N" string reads plural, as today). */
export function pointsWord(points: number | string): string {
  return points === 1 ? t("{points} pt", { points }) : t("{points} pts", { points });
}

/** "1 line of code", "27 lines of code" (the inspect overlay's size line). */
export function codeLinesWord(loc: number): string {
  const n = { n: formatNumber(loc) };
  return loc === 1 ? t("{n} line of code", n) : t("{n} lines of code", n);
}

/** "1 patch", "4 patches" (the patch notes' counts). */
export function patchCountWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} patch", n) : t("{n} patches", n);
}

/** "1 snapshot", "4 snapshots" (the patch notes' and legend's snapshot counts). */
export function snapshotCountWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1 ? t("{n} snapshot", n) : t("{n} snapshots", n);
}

/** "<name> (copy)", "<name> (copy 2)" (a duplicate's name; the number is a name, not a count). */
export function copyNameWord(base: string, number: number): string {
  return number === 1 ? t("{name} (copy)", { name: base }) : t("{name} (copy {number})", { name: base, number });
}

/** "You cleared today's Infinite Assault in 1 turn.", "... in 3 turns." (the repelled screen). */
export function assaultTurnsWord(turns: number): string {
  const n = { turns: formatNumber(turns) };
  return turns === 1
    ? t("You cleared today's Infinite Assault in {turns} turn.", n)
    : t("You cleared today's Infinite Assault in {turns} turns.", n);
}

/** "Collect 1 copy of this card to buy its looks", "Collect 3 copies ..." (the looks screen). */
export function copiesWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1
    ? t("Collect {count} copy of this card to buy its looks", n)
    : t("Collect {count} copies of this card to buy its looks", n);
}

/** "1 card in hand", "5 cards in hand" (the co-op teammate's hand). */
export function handCardsWord(hand: number): string {
  const n = { count: formatNumber(hand) };
  return hand === 1 ? t("{count} card in hand", n) : t("{count} cards in hand", n);
}

/** "You're ready. 1 card goes back ...", "You're ready. 3 cards go back ..." (the mulligan's ready line). */
export function readyBackWord(back: number): string {
  const n = { count: formatNumber(back) };
  return back === 1
    ? t("You're ready. {count} card goes back and is redrawn once your opponent is ready too.", n)
    : t("You're ready. {count} cards go back and are redrawn once your opponent is ready too.", n);
}

/** "1 player is still playing placements.", "4 players are ..." (the leaderboard's raisins line). */
export function placementPlayersWord(count: number): string {
  const n = { n: formatNumber(count) };
  return count === 1
    ? t("{n} player is still playing placements.", n)
    : t("{n} players are still playing placements.", n);
}

/** "1 game played in the last hour", "3 games played ..." (the play shell's recent games). */
export function recentGamesWord(games: number): string {
  const n = { count: formatNumber(games) };
  return games === 1 ? t("{count} game played in the last hour", n) : t("{count} games played in the last hour", n);
}

/** "Your move in 1 game", "Your move in 3 games" (the daily play mode's line). */
export function yourMoveWord(count: number): string {
  const n = { count: formatNumber(count) };
  return count === 1 ? t("Your move in {count} game", n) : t("Your move in {count} games", n);
}

/** "1 output hidden: not enough games", "4 outputs hidden ..." (a drill-down's hidden rows). */
export function outputsHiddenWord(hidden: number): string {
  const n = { count: formatNumber(hidden) };
  return hidden === 1
    ? t("{count} output hidden: not enough games", n)
    : t("{count} outputs hidden: not enough games", n);
}

/** "1 outcome from another edition hidden", "4 outcomes from other editions hidden". */
export function outcomesHiddenWord(hidden: number): string {
  const n = { count: formatNumber(hidden) };
  return hidden === 1
    ? t("{count} outcome from another edition hidden", n)
    : t("{count} outcomes from other editions hidden", n);
}
