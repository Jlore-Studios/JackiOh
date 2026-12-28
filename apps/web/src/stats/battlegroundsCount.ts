// R9961000: the writing side of `battlegroundsTally.ts`, which only the live game's screen asks for.

import { setStored } from "../net/storage.ts";
import { loadBattlegroundsTally, unsaved, type BattlegroundsTally } from "./battlegroundsTally.ts";
import { BATTLEGROUNDS_OPEN_GAMES_MAX, BATTLEGROUNDS_TALLY_KEY, BATTLEGROUNDS_TALLY_VERSION } from "./config.ts";

/** False when storage refused the write. */
function save(tally: BattlegroundsTally): boolean {
  return setStored(BATTLEGROUNDS_TALLY_KEY, JSON.stringify({ v: BATTLEGROUNDS_TALLY_VERSION, ...tally }));
}

/** Keeps a game the viewer is still in, to be counted once. False when storage refused. */
export function keepBattlegroundsGame(gameId: string): boolean {
  const tally = loadBattlegroundsTally();
  if (tally === null) return false;
  if (tally.open.includes(gameId)) return true;
  return save({ games: tally.games, open: [...tally.open, gameId].slice(-BATTLEGROUNDS_OPEN_GAMES_MAX) });
}

/**
 * Counts a game in which the viewer has a place, once: the write that counts it takes it off the open games, and one
 * not among them was counted already, or was never seen live here. `onlyHere`: this board saw it live and storage
 * would not keep it, so this board alone can count it.
 */
export function finishBattlegroundsGame(gameId: string, onlyHere = false): void {
  const tally = loadBattlegroundsTally();
  if (tally === null) {
    if (onlyHere) unsaved.games += 1;
    return;
  }
  if (!tally.open.includes(gameId) && !onlyHere) return;
  if (!save({ games: tally.games + 1, open: tally.open.filter((id) => id !== gameId) })) unsaved.games += 1;
}
