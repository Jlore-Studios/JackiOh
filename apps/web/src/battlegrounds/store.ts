// What Battlegrounds' screens read and call, whoever holds the lobby: the game in this browser (`local.ts`) or a
// socket (`online.ts`). It carries a view and never the lobby's state (CLAUDE.md rule 7).

import { createContext, useContext, useSyncExternalStore, type ReactNode } from "react";

import type { BgAction, BgFightView, BgOwnView, BgShopView, BgView } from "@jackioh/run";

import type { SeatLoadout } from "../cards/loadouts.ts";
import type { BgWatchTurn } from "../wire/generated/BgWatchTurn.ts";

/** A refused action's sentence, in the crate's English; `count` tells two of the same apart. */
export type BgRefusal = { text: string; count: number };

/** A living player as they see their own game, their fight of the round with them (R9939000). */
export type BgWatched = { view: BgView; fight: BgFightView | null };

export type BgTable = {
  view: BgView;
  /**
   * When this phase's time is up, on this tab's monotonic clock (see `anchorDeadline`), or null while no clock
   * runs. In a combat that is when the damage lands whether or not it was watched, so a fight is played back
   * within it (R9261000).
   */
  deadline: number | null;
  /** The viewer's fight of the round, while the phase is the combat. */
  fight: BgFightView | null;
  refusal: BgRefusal | null;
  /** R9962000: what each seat wears, in seat order; null where the host names nothing. */
  loadouts: readonly SeatLoadout[] | null;
  /** Whom the viewer watches once they are out; absent while they play, and where the host shows nobody. */
  watching?: BgWatched | null;
  /** R9974000: how often a puzzle's table was put back; between two counts nothing happened that could be told. */
  rewinds?: number;
};

export type BgStore = {
  subscribe: (listener: () => void) => () => void;
  table: () => BgTable;
  /** Asks for an action. Its refusal arrives in the table, since a server's comes later. */
  act: (action: BgAction) => void;
  /** The fight of this round has been seen, its damage too: the phase may end for this seat. */
  next: () => void;
  /** Watches the next living player, or the one before. */
  watch?: (turn: BgWatchTurn) => void;
};

export const BattlegroundsContext = createContext<BgStore | null>(null);

/** The way off a game that is still on, or null where nothing would be left behind. */
export const WayOutContext = createContext<(() => void) | null>(null);

/** Whose seat it is for one who watches a friend and has none in the game (R9939001). */
export const NO_SEAT = -1;

/** The viewer's own seat while the store above is another player's (R9939000); null where they play it themselves. */
export const SpectatorContext = createContext<number | null>(null);

/** R9974000: what a puzzle's table has in place of the standings, the round, its clock and Ready. */
export type PuzzleTable = {
  enemy: BgOwnView;
  /** The shop the next Refresh shows, or null when there is none. */
  next: BgShopView | null;
  goal: ReactNode;
  tools: ReactNode;
  submit: ReactNode;
  /** Drawn for the shop's own bar, while nothing can be chosen; null otherwise. */
  bar: ReactNode | null;
  /** Nothing is asked of the shop now. */
  locked: boolean;
};

/** Null in the mode itself. */
export const PuzzleTableContext = createContext<PuzzleTable | null>(null);

export type Battlegrounds = BgTable & Pick<BgStore, "act" | "next">;

export function useBattlegrounds(): Battlegrounds {
  const store = useContext(BattlegroundsContext);
  if (store === null) throw new Error("useBattlegrounds() needs a BattlegroundsContext above it");
  const table = useSyncExternalStore(store.subscribe, store.table, store.table);
  return { ...table, act: store.act, next: store.next };
}

const NOTHING = (): void => undefined;

/** The watched player's table as a store of its own, for the screens that draw one. Nothing asked of it goes anywhere. */
export function watchedStore(host: BgStore): BgStore {
  let from: BgTable | null = null;
  let shown: BgTable | null = null;
  return {
    subscribe: host.subscribe,
    table: () => {
      const table = host.table();
      if (shown === null || table !== from) {
        // Once there is nobody to watch the screens are on their way out, and keep whom they showed.
        shown = table.watching ? { ...table.watching, deadline: table.deadline, refusal: null, loadouts: table.loadouts } : (shown ?? table);
        from = table;
      }
      return shown;
    },
    act: NOTHING,
    next: NOTHING,
  };
}
