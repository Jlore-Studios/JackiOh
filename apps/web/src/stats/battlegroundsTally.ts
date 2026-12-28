// R9961000: the device's count of finished Battlegrounds games, which the homescreen's hand reads for the mode's share
// of the player's games. Apart from `store.ts`'s tally on purpose: that one opens R639's rotation, fills "Your table"
// and is uploaded, and Battlegrounds raises none of those. Optional, untrusted localStorage, as `gameLogs.ts`'s: a
// malformed value reads as nothing, and every call reads storage afresh, so two tabs count one game once. The reading
// side alone, which the first screen holds; `battlegroundsCount.ts` writes.

import { getStoredRaw, parseStoredJson } from "../net/storage.ts";
import { isStringArray } from "../wire/json.ts";
import { BATTLEGROUNDS_TALLY_KEY, BATTLEGROUNDS_TALLY_VERSION } from "./config.ts";
import { count } from "./store.ts";

/** `open`: the games seen live and not yet counted, oldest first. */
export type BattlegroundsTally = { readonly games: number; readonly open: readonly string[] };

const NONE: BattlegroundsTally = { games: 0, open: [] };

/** Games counted while storage refused to keep them: this page's alone. */
export const unsaved = { games: 0 };

function tallyFrom(value: Record<string, unknown>): BattlegroundsTally {
  if (value.v !== BATTLEGROUNDS_TALLY_VERSION) return NONE;
  return { games: count(value.games), open: isStringArray(value.open) ? value.open : [] };
}

/** Null when storage cannot be read. */
export function loadBattlegroundsTally(): BattlegroundsTally | null {
  const raw = getStoredRaw(BATTLEGROUNDS_TALLY_KEY);
  return raw === undefined ? null : parseStoredJson(raw, tallyFrom, () => NONE);
}

export function readBattlegroundsGames(): number {
  return (loadBattlegroundsTally()?.games ?? 0) + unsaved.games;
}

/** R9961000: the chance that a visit's hand is a Battlegrounds one, from the two tallies. No games is none. */
export function battlegroundsShare(battlegroundsGames: number, cardGames: number): number {
  const total = battlegroundsGames + cardGames;
  return total === 0 ? 0 : battlegroundsGames / total;
}
