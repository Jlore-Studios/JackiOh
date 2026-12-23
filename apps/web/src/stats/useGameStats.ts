// Log a game as it is played (R639), beside `useGameAudio`: what the player was shown goes into the device's
// totals once, when it is over, and only for the player's own game (online and practice, not a tutorial, hotseat
// game or test fixture). A game with an id keeps its log on the device until it is counted (R8940000), so one that
// ends while its board is closed counts when it is next opened. Nothing it does reaches the board.

import { useEffect, useRef } from "react";
import type { PlayerView } from "@jackioh/shared";

import { newEventsSince } from "../game/animations.ts";
import { gameLogKey, keepGameLog, readGameLog, takeGameLog } from "./gameLogs.ts";
import { EMPTY_LOG, type GameLog } from "./model.ts";
import { recordGame } from "./store.ts";
import { syncPlayerStats } from "./sync.ts";
import { observe, outcomeOfView } from "./track.ts";

/** `gameId`: the match's id, for a game whose board can be closed and reopened; fixed for a mount. */
export function useGameStats(view: PlayerView, enabled: boolean, gameId?: string): void {
  const log = useRef<GameLog>(EMPTY_LOG);
  const previous = useRef<PlayerView | null>(null);
  const recorded = useRef(false);
  /** R8940000: whether any write of this game's entry was kept, and whether the last one was. */
  const stored = useRef({ ever: false, last: true });
  /** R8940000: this mount has seen its identified game over, so it is done with it. */
  const finished = useRef(false);

  useEffect(() => {
    if (!enabled || previous.current === view || finished.current) return;
    const before = previous.current;
    previous.current = view;
    const key = gameId === undefined ? null : gameLogKey(gameId, view.viewer);
    // R8940000: a mount picks up the log an earlier sitting kept.
    if (key !== null && before === null) log.current = readGameLog(key) ?? EMPTY_LOG;

    const outcome = outcomeOfView(view);
    if (outcome === null) {
      // A new game on the same board: the last was logged, so start a fresh log.
      if (recorded.current) {
        recorded.current = false;
        log.current = EMPTY_LOG;
      }
    }
    // `view.events` is a sliding window (§10.8), so only what is new is counted; a seat's first view has no
    // earlier one to compare.
    const fresh = before === null || before.viewer !== view.viewer ? [] : newEventsSince(before.events, view.events);
    log.current = observe(log.current, view, fresh, before);

    const sawLive = before !== null && outcomeOfView(before) === null;
    if (key === null) {
      // A game with no id: a mount whose first view is already over (a remount after a replay) records nothing,
      // since it either counted already or has an empty log.
      if (outcome === null || recorded.current || !sawLive) return;
    } else if (outcome === null) {
      // Once an entry of this mount's was kept, only one still held is updated: another tab may have counted it.
      const kept = keepGameLog(key, log.current, !stored.current.ever);
      stored.current = { ever: stored.current.ever || kept, last: kept };
      return;
    } else {
      finished.current = true;
      // R8940000: the entry is removed as the game is counted, and none means it was counted here already or was
      // never open here while live. Where storage refuses, only a board that saw the game live counts it.
      const taken = takeGameLog(key);
      if (taken !== "taken" && !(sawLive && (taken === "refused" || !stored.current.last))) return;
    }
    recorded.current = true;
    recordGame(log.current, outcome);
    void syncPlayerStats();
  }, [view, enabled, gameId]);
}
