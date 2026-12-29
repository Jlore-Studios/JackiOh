// What Battlegrounds' screens read and call, whoever holds the lobby: the game in this browser (`local.ts`) or a
// socket (`online.ts`). It carries a view and never the lobby's state (CLAUDE.md rule 7).

import { createContext, useContext, useSyncExternalStore } from "react";

import type { BgAction, BgFightView, BgView } from "@jackioh/run";

import type { SeatLoadout } from "../cards/loadouts.ts";

/** A refused action's sentence, in the crate's English; `count` tells two of the same apart. */
export type BgRefusal = { text: string; count: number };

export type BgTable = {
  view: BgView;
  /**
   * When this phase's time is up, in `Date.now()`'s ms, or null while no clock runs. In a combat that is when the
   * damage lands whether or not it was watched, so a fight is played back within it (R9261000).
   */
  deadline: number | null;
  /** The viewer's fight of the round, while the phase is the combat. */
  fight: BgFightView | null;
  refusal: BgRefusal | null;
  /** R9962000: what each seat wears, in seat order; null where the host names nothing. */
  loadouts: readonly SeatLoadout[] | null;
};

export type BgStore = {
  subscribe: (listener: () => void) => () => void;
  table: () => BgTable;
  /** Asks for an action. Its refusal arrives in the table, since a server's comes later. */
  act: (action: BgAction) => void;
  /** The fight of this round has been seen, its damage too: the phase may end for this seat. */
  next: () => void;
};

export const BattlegroundsContext = createContext<BgStore | null>(null);

/** The way off a game that is still on, or null where nothing would be left behind. */
export const WayOutContext = createContext<(() => void) | null>(null);

export type Battlegrounds = BgTable & Pick<BgStore, "act" | "next">;

export function useBattlegrounds(): Battlegrounds {
  const store = useContext(BattlegroundsContext);
  if (store === null) throw new Error("useBattlegrounds() needs a BattlegroundsContext above it");
  const table = useSyncExternalStore(store.subscribe, store.table, store.table);
  return { ...table, act: store.act, next: store.next };
}
