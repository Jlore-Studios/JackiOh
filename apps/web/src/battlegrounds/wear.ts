// What each seat of a lobby wears (R9962002), as its host said when the game began (R9962000): the picks of `BgTable.loadouts`,
// or the defaults where a host names none. Drawn state only (CLAUDE.md rule 7).

import type { BgFightView } from "@jackioh/run";

import { DEFAULT_CARD_COSMETICS } from "../cards/cosmetics.ts";
import type { SeatLoadout, SeatLoadouts } from "../cards/loadouts.ts";
import { useCardSettings } from "../cards/settings.ts";
import { useBattlegrounds } from "./store.ts";

/** Every kind's default, and no card with a pick of its own. */
export const PLAIN_LOADOUT: SeatLoadout = Object.freeze({ seat: DEFAULT_CARD_COSMETICS, cards: {} });

/** What `seat`'s cards wear: none's, and with "Show opponents' cosmetics" off another seat's, the defaults (R1834004). */
export function useSeatLoadout(seat: number | null): SeatLoadout {
  const { view, loadouts } = useBattlegrounds();
  const { opponentCosmetics } = useCardSettings();
  if (seat === null || (seat !== view.seat && !opponentCosmetics)) return PLAIN_LOADOUT;
  return loadouts?.[seat] ?? PLAIN_LOADOUT;
}

/** The two sides' of `fight`, watched by `seat`, or null where the host names none. */
export function fightLoadouts(loadouts: readonly SeatLoadout[] | null, fight: BgFightView, seat: number): SeatLoadouts | null {
  if (loadouts === null) return null;
  const own = loadouts[seat] ?? PLAIN_LOADOUT;
  const theirs = loadouts[fight.foe.seat] ?? PLAIN_LOADOUT;
  return fight.side === "p1" ? { p1: own, p2: theirs } : { p1: theirs, p2: own };
}
