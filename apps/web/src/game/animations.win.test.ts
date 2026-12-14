// R7053000: a game-winning card's win piece in the queue. A `gameOver` naming a card with a win piece
// (`wonBy`, R7053001) is held for that piece, a beat of its own outside the action's one set piece, and
// lands WIN_LAND_MS after it; the queue settles (and the result overlay shows) only once it ends. Big
// moments "short" holds it shorter; "off", Reduce motion and the effects off hold nothing, and neither
// does a `gameOver` naming no card. A tap skips it, as every set piece.

import type { GameEvent } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { WIN_HOLD_MS, WIN_LAND_MS, winClaim } from "../fx/wins/index.ts";
import type { FxBigMoments, FxIntensity } from "../fx/settings.ts";
import { baseView } from "../test/fixtures.ts";
import {
  SET_PIECE_HOLD_CAP_MS,
  SET_PIECE_HOLD_MS,
  SET_PIECE_SHORT_HOLD_MS,
  createAnimationQueue,
  planEntries,
  setPieceEntries,
  type AnimationQueueOptions,
  type SetPieceClaimer,
} from "./animations.ts";

const view = baseView();
const SUMMIT = "meditative-008";
const won = (wonBy?: string): GameEvent => ({ type: "gameOver", winner: "p1", reason: "won-by-effect", ...(wonBy === undefined ? {} : { wonBy }) });
const play = (defId: string): GameEvent => ({ type: "cardPlayed", player: "p1", instanceId: `i-${defId}`, defId, costPaid: 3 });

/** The board's chain as Game.tsx wires it, with a fixture set piece for `spell-fixture`'s play. */
const chain: SetPieceClaimer = (entry) =>
  winClaim(entry) ?? (entry.events.some((e) => e.type === "cardPlayed" && e.defId === "spell-fixture") ? { key: "fixture", holdMs: SET_PIECE_HOLD_MS } : null);

type Settings = { speed?: number; intensity?: FxIntensity; bigMoments?: FxBigMoments };

/** A queue whose timers run only when the test says. */
function queueOf(settings: Settings = {}, over: Partial<AnimationQueueOptions> = {}) {
  const timers: { ms: number; run: () => void }[] = [];
  let settled = 0;
  const queue = createAnimationQueue({
    reducedMotion: false,
    schedule: (run, ms) => {
      timers.push({ ms, run });
    },
    settings: () => ({ speed: settings.speed ?? 1, motion: "system", intensity: settings.intensity ?? "normal", bigMoments: settings.bigMoments ?? "full" }),
    setPieceOf: chain,
    onSettled: () => {
      settled += 1;
    },
    ...over,
  });
  return { queue, timers, settled: () => settled };
}

describe("R7053000 a win piece holds the gameOver entry", () => {
  it("R7053000 a gameOver naming a card holds its win piece before the queue settles", () => {
    const { queue, timers, settled } = queueOf();
    queue.enqueue([won(SUMMIT)], view);
    const entry = queue.inFlight();
    expect(entry?.type).toBe("gameOver");
    expect(entry?.setPiece).toEqual({ key: "summitStar", holdMs: WIN_HOLD_MS.summitStar });
    expect(entry?.durationMs).toBe(WIN_HOLD_MS.summitStar + WIN_LAND_MS);
    // Not settled: the result overlay waits for the piece.
    expect(settled()).toBe(0);
    expect(timers.map((t) => t.ms)).toEqual([WIN_HOLD_MS.summitStar + WIN_LAND_MS]);
    timers[0]?.run();
    expect(queue.idle()).toBe(true);
    expect(settled()).toBe(1);
  });

  it("R7053000 the win hold is a beat of its own beside the action's set piece", () => {
    const planned = planEntries([play("spell-fixture"), won(SUMMIT)], view, false);
    const entries = setPieceEntries(planned, chain, { reduced: false, bigMoments: "full", speed: 1 });
    expect(entries.map((entry) => entry.setPiece?.key)).toEqual(["fixture", "summitStar"]);
    // A win piece's claim never takes the action's one set piece from another entry.
    const both = setPieceEntries(planEntries([won(SUMMIT), play("spell-fixture")], view, false), chain, { reduced: false, bigMoments: "full", speed: 1 });
    expect(both.map((entry) => entry.setPiece?.key)).toEqual(["summitStar", "fixture"]);
  });

  it("R7053000 Big moments short holds at most SET_PIECE_SHORT_HOLD_MS", () => {
    const { queue } = queueOf({ bigMoments: "short" });
    queue.enqueue([won(SUMMIT)], view);
    expect(queue.inFlight()?.setPiece?.holdMs).toBe(SET_PIECE_SHORT_HOLD_MS);
    expect(queue.inFlight()?.durationMs).toBe(SET_PIECE_SHORT_HOLD_MS + WIN_LAND_MS);
  });

  it("R7053000 the hold scales with the speed and stays under SET_PIECE_HOLD_CAP_MS", () => {
    const { queue } = queueOf({ speed: 0.25 });
    queue.enqueue([won("infiniteassault-216-1")], view);
    expect(queue.inFlight()?.setPiece?.holdMs).toBe(SET_PIECE_HOLD_CAP_MS);
    const fast = queueOf({ speed: 2 });
    fast.queue.enqueue([won(SUMMIT)], view);
    expect(fast.queue.inFlight()?.setPiece?.holdMs).toBe(WIN_HOLD_MS.summitStar / 2);
  });

  it("R7053000 reduced motion, effects off and Big moments off hold nothing", () => {
    for (const run of [queueOf({ bigMoments: "off" }), queueOf({ intensity: "off" }), queueOf({}, { reducedMotion: true })]) {
      run.queue.enqueue([won(SUMMIT)], view);
      expect(run.queue.idle()).toBe(true);
      expect(run.timers).toEqual([]);
      expect(run.settled()).toBe(1);
    }
    // The Duos teammate's silent board plays no set piece.
    const silent = queueOf({}, { setPieces: false });
    silent.queue.enqueue([won(SUMMIT)], view);
    expect(silent.queue.idle()).toBe(true);
  });

  it("R7053000 no wonBy holds nothing", () => {
    for (const event of [
      won(),
      { type: "gameOver", winner: "p2", reason: "hero-death" },
      { type: "gameOver", winner: "draw", reason: "alt-win" },
      // A card with no win piece, and R97's sentinel, claim nothing either.
      won("core-001"),
      won("hidden"),
    ] satisfies GameEvent[]) {
      const { queue, timers, settled } = queueOf();
      queue.enqueue([event], view);
      expect(queue.idle()).toBe(true);
      expect(timers).toEqual([]);
      expect(settled()).toBe(1);
    }
  });

  it("R7053000 a tap skips the win hold", () => {
    const { queue, settled } = queueOf();
    queue.enqueue([won(SUMMIT)], view);
    expect(queue.inFlight()?.setPiece?.key).toBe("summitStar");
    expect(queue.skip()).toBe(true);
    expect(queue.idle()).toBe(true);
    expect(settled()).toBe(1);
  });
});
