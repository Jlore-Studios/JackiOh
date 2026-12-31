// The queue of premoves over a board (premoves.ts): what the board may offer while the other player's turn runs, and the
// queue sent move by move as the player's own starts. It lives in the page alone: a reload, another game or leaving the
// board drops it, and nothing of it reaches the server before a move runs.

import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";

import type { ActionBody, PlayerId, PlayerView } from "@jackioh/shared";

import type { CardLookup } from "../game/catalog.ts";
import type { Highlight } from "../game/contract.ts";
import { premoveLabel } from "./premoveWords.ts";
import { NO_PREMOVES, isPremove, isShort, leftOf, marksOf, narrow, queueMove, stepQueue, takeBack, withLeft, withoutShortGlow, type PremoveMark, type PremoveQueue } from "./premoves.ts";

/** One queue a seat, so a device handed over in a hotseat game shows neither player the other's. */
function createStore() {
  const queues = new Map<PlayerId, PremoveQueue>();
  const listeners = new Set<() => void>();
  return {
    of: (seat: PlayerId): PremoveQueue => queues.get(seat) ?? NO_PREMOVES,
    set: (seat: PlayerId, queue: PremoveQueue): void => {
      if ((queues.get(seat) ?? NO_PREMOVES) === queue) return;
      queues.set(seat, queue);
      for (const listener of [...listeners]) listener();
    },
    subscribe: (listener: () => void): (() => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

/** What the board's parts draw of the queue. */
export type PremoveBoard = {
  queue: PremoveQueue;
  /** What the player does now is queued, not played. */
  queuing: boolean;
  marks: ReadonlyMap<string, readonly PremoveMark[]>;
  /** Whether a listed move costs more than the queue leaves. */
  short: (body: ActionBody) => boolean;
  /** Takes back the move numbered `n` and all after it. */
  onTakeBack: (n: number) => void;
  onClear: () => void;
};

/** Null in every other mode, on a replay and for a watcher. */
export const PremoveContext = createContext<PremoveBoard | null>(null);

export function usePremoveBoard(): PremoveBoard | null {
  return useContext(PremoveContext);
}

export type Premoves = {
  /** Null where there is nothing to queue and nothing queued. */
  board: PremoveBoard | null;
  /** The moves the board offers: `legal` itself, with what may be queued added, or without the player's moves while the queue runs. */
  legal: readonly ActionBody[];
  /** `view` with what the queue leaves to spend. */
  counted: (view: PlayerView) => PlayerView;
  /** Queues `body` if it is a move to queue now, or drops it on a board that offers none; false leaves it to be sent. */
  take: (body: ActionBody) => boolean;
  /** `highlight` without the green of a card the queue leaves too little to pay for. */
  unlit: (highlight: Highlight) => Highlight;
};

export function usePremoves({
  view,
  shown,
  legal,
  error,
  off,
  lookup,
  onAction,
}: {
  /** The newest view, and the one the board shows. */
  view: PlayerView;
  shown: PlayerView;
  /** The engine's moves for the shown view. */
  legal: readonly ActionBody[];
  error: string | null;
  /** A replay's or a watcher's board. */
  off: boolean;
  lookup: CardLookup | null;
  onAction: (body: ActionBody) => void;
}): Premoves {
  const [store] = useState(createStore);
  const queue = useSyncExternalStore(store.subscribe, () => store.of(shown.viewer));
  const ready = shown === view;

  useEffect(() => {
    if (off || view.jlards === undefined) return;
    const next = stepQueue(store.of(view.viewer), { view, ready, error });
    store.set(view.viewer, next.queue);
    if (next.send !== undefined) onAction(next.send);
  }, [store, queue, off, view, ready, error, onAction]);

  const waits = !off && shown.result === null && shown.pending?.forYou !== true;
  const offered = waits ? shown.jlards?.premoves : undefined;
  // R10440001: a board on the way to the newest view offers nothing, but on the other player's turn the queue stands.
  const passing = waits && !ready && shown.jlards !== undefined && shown.active !== shown.viewer && shown.phase !== "setup" && shown.phase !== "mulligan";
  const queuing = offered !== undefined || passing;
  const running = !queuing && queue.moves.length > 0 && !off;

  const moves = useMemo(() => {
    if (offered !== undefined) return [...legal, ...narrow(shown, offered, queue.moves.map(({ body }) => body))];
    return running ? legal.filter((body) => !isPremove(body)) : legal;
  }, [offered, running, legal, shown, queue.moves]);

  // One function for the board's life: every click handler of every mode is built on it (Game.tsx `dispatch`).
  const reads = useRef({ queuing, offers: offered !== undefined, shown, lookup });
  useLayoutEffect(() => {
    reads.current = { queuing, offers: offered !== undefined, shown, lookup };
  });
  const take = useCallback(
    (body: ActionBody): boolean => {
      const now = reads.current;
      const seat = now.shown.viewer;
      if (now.queuing && isPremove(body)) {
        // Taken all the same: sent, it would be a move out of turn.
        if (!now.offers) return true;
        store.set(seat, queueMove(store.of(seat), { body, label: premoveLabel(now.lookup, now.shown, body) }, now.shown.turn));
        return true;
      }
      // A move made by hand answers the notice of a stopped queue.
      if (store.of(seat).stop !== null) store.set(seat, NO_PREMOVES);
      return false;
    },
    [store],
  );

  const onTakeBack = useCallback((n: number) => store.set(shown.viewer, takeBack(store.of(shown.viewer), n)), [store, shown.viewer]);
  // A move already sent is then answered as any other is.
  const onClear = useCallback(() => store.set(shown.viewer, NO_PREMOVES), [store, shown.viewer]);

  const left = useMemo(() => leftOf(shown, queue.moves.map(({ body }) => body)), [shown, queue.moves]);
  const board = useMemo<PremoveBoard | null>(
    () =>
      off || (!queuing && queue === NO_PREMOVES)
        ? null
        : { queue, queuing, marks: marksOf(shown, queue), short: (body) => queuing && queue.moves.length > 0 && isShort(shown, left, body), onTakeBack, onClear },
    [off, queuing, queue, shown, left, onTakeBack, onClear],
  );
  const counting = queuing && queue.moves.length > 0;
  const counted = useCallback((drawn: PlayerView): PlayerView => (counting ? withLeft(drawn, left) : drawn), [counting, left]);
  const unlit = useCallback((lit: Highlight): Highlight => (counting ? withoutShortGlow(lit, shown, left, moves) : lit), [counting, shown, left, moves]);

  return { board, legal: moves, counted, take, unlit };
}
