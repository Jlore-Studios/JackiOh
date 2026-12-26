// What Battlegrounds' screens read and call, whoever holds the lobby: the game in this browser (`local.ts`) or, later,
// a socket. It carries a view and never the lobby's state (CLAUDE.md rule 7).

import { createContext, useContext, useSyncExternalStore } from "react";

import type { BgAction, BgFight, BgView } from "@jackioh/run";

/** A refused action's sentence, in the crate's English; `count` tells two of the same apart. */
export type BgRefusal = { text: string; count: number };

export type BgTable = {
  view: BgView;
  /** When this phase's time is up, in `Date.now()`'s ms, or null while no clock runs. */
  deadline: number | null;
  /** The viewer's fight of the round, while the phase is the combat. */
  fight: BgFight | null;
  refusal: BgRefusal | null;
};

export type BgStore = {
  subscribe: (listener: () => void) => () => void;
  table: () => BgTable;
  /** Asks for an action. Its refusal arrives in the table, since a server's comes later. */
  act: (action: BgAction) => void;
  /** Done watching the fight. */
  next: () => void;
};

export const BattlegroundsContext = createContext<BgStore | null>(null);

export type Battlegrounds = BgTable & Pick<BgStore, "act" | "next">;

export function useBattlegrounds(): Battlegrounds {
  const store = useContext(BattlegroundsContext);
  if (store === null) throw new Error("useBattlegrounds() needs a BattlegroundsContext above it");
  const table = useSyncExternalStore(store.subscribe, store.table, store.table);
  return { ...table, act: store.act, next: store.next };
}
