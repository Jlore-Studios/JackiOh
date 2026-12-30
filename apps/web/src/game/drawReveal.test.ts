// R10185000: which draws are shown large (drawReveal.ts), as the queue marks them.

import type { CardView, GameEvent, PlayerView } from "@jackioh/shared";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { ANIMATIONS, createAnimationQueue, type AnimationEntry } from "./animations.ts";
import { DRAW_REVEAL_HOLD_MS, DRAW_REVEAL_HOME_MS, DRAW_REVEAL_OUT_MS } from "./config.ts";
import { drawRevealEntries, drawRevealTimes, freePlace } from "./drawReveal.ts";

const drawn = (instanceId: string, player: "p1" | "p2" = "p1", defId = "core-055"): GameEvent => ({ type: "drawn", player, instanceId, defId });
const TURN: GameEvent = { type: "turnStarted", player: "p1", turn: 2 };

const holding = (ids: readonly string[], over: Partial<PlayerView> = {}): PlayerView =>
  baseView({ you: emptySide("p1", { hand: ids.map((instanceId): CardView => card({ instanceId, defId: "core-055" })) }), ...over });

type Options = { newest: PlayerView | null; planned?: PlayerView; reducedMotion?: boolean };

/** The entries the queue starts for `events`, with their marks, as `Game` feeds it. */
function started(events: readonly GameEvent[], { newest, planned = holding([]), reducedMotion = false }: Options): AnimationEntry[] {
  const timers: (() => void)[] = [];
  const queue = createAnimationQueue({ schedule: (fn) => timers.push(fn), reducedMotion, drawRevealIn: () => newest });
  const out: AnimationEntry[] = [];
  queue.subscribeSignals((signal) => {
    if (signal.kind === "start" || signal.kind === "still") out.push(signal.entry);
  });
  queue.enqueue(events, planned);
  for (let fire = timers.shift(); fire !== undefined; fire = timers.shift()) fire();
  return out;
}

const marks = (entries: readonly AnimationEntry[]): string[] => entries.flatMap((entry) => [...(entry.drawReveal ?? [])]);

/** Both stores back at their defaults, what they saved included. */
function reset(): void {
  window.localStorage.clear();
  resetFxSettingsForTests();
  __resetSettingsForTests();
}

beforeEach(reset);
afterEach(reset);

describe("R10185000 which draws are shown large", () => {
  it("R10185000 marks a draw the newest view holds in your hand", () => {
    expect(marks(started([drawn("c50")], { newest: holding(["c50"]) }))).toEqual(["c50"]);
    expect(marks(started([drawn("c50"), drawn("c51")], { newest: holding(["c50", "c51"]) }))).toEqual(["c50", "c51"]);
    expect(marks(started([drawn("c50")], { newest: holding([]) })), "gone from the hand by the newest view").toEqual([]);
  });

  it("R10185000 marks no opponent's draw, burned card, cast on draw or fatigue", () => {
    expect(marks(started([drawn("c60", "p2")], { newest: holding(["c60"]) })), "the opponent's").toEqual([]);
    expect(marks(started([drawn("hidden", "p2", "hidden")], { newest: holding([]) }))).toEqual([]);
    const burned: GameEvent[] = [drawn("c90"), { type: "burned", instanceId: "c90", defId: "core-055", owner: "p1" }];
    expect(marks(started(burned, { newest: holding(["c90"]) })), "burned by a full hand").toEqual([]);
    const cast: GameEvent[] = [drawn("c21"), { type: "cardPlayed", player: "p1", instanceId: "c21", defId: "core-021", costPaid: 0 }];
    expect(marks(started(cast, { newest: holding(["c21"]) })), "cast as it is drawn").toEqual([]);
    const set: GameEvent[] = [
      drawn("c22"),
      { type: "cardPlayed", player: "p1", instanceId: "c23", formerId: "c22", defId: "core-021", costPaid: 1 },
    ];
    expect(marks(started(set, { newest: holding(["c22"]) })), "set face down under a fresh id").toEqual([]);
    expect(marks(started([{ type: "fatigue", player: "p1", count: 1, amount: 1 }], { newest: holding(["c50"]) }))).toEqual([]);
    expect(marks(started([{ type: "addedToHand", player: "p1", instanceId: "c50", defId: "core-055" }], { newest: holding(["c50"]) }))).toEqual([]);
  });

  it("R10185000 marks no mulligan replacement, and marks the first turn's draw in the same batch", () => {
    const planned = holding([], { phase: "mulligan" });
    const newest = holding(["c1", "c2", "c3"]);
    expect(marks(started([drawn("c1"), drawn("c2")], { newest, planned })), "no turn yet").toEqual([]);
    expect(marks(started([drawn("c1"), drawn("c2"), TURN, drawn("c3")], { newest, planned }))).toEqual(["c3"]);
  });

  it("R10185000 marks nothing under reduced motion, effects off, Low graphics or on a silent board", () => {
    const newest = holding(["c50"]);
    const events = [drawn("c50")];
    expect(marks(started(events, { newest, reducedMotion: true }))).toEqual([]);
    writeSettings({ reduceMotion: true });
    expect(marks(started(events, { newest }))).toEqual([]);
    reset();
    setFxSettings({ motion: "reduce" });
    expect(marks(started(events, { newest }))).toEqual([]);
    reset();
    setFxSettings({ intensity: "off" });
    expect(marks(started(events, { newest }))).toEqual([]);
    reset();
    writeSettings({ lowGraphics: true });
    expect(marks(started(events, { newest }))).toEqual([]);
    reset();
    expect(marks(started(events, { newest: null })), "a silent board names no view").toEqual([]);
    expect(marks(started(events, { newest }))).toEqual(["c50"]);
  });

  it("R10185000 leaves the drawn entry at 250 ms, and speed scales the reveal (R201)", () => {
    const [entry] = started([drawn("c50")], { newest: holding(["c50"]) });
    expect(entry?.durationMs).toBe(ANIMATIONS.drawn.durationMs);
    expect(ANIMATIONS.drawn.durationMs).toBe(250);
    expect(drawRevealTimes(1)).toEqual({ outMs: DRAW_REVEAL_OUT_MS, holdMs: DRAW_REVEAL_HOLD_MS, homeMs: DRAW_REVEAL_HOME_MS });
    expect(DRAW_REVEAL_OUT_MS + DRAW_REVEAL_HOLD_MS + DRAW_REVEAL_HOME_MS).toBe(900);
    expect(drawRevealTimes(2)).toEqual({ outMs: 150, holdMs: 150, homeMs: 150 });
  });

  it("R10185000 leaves an entry of no duration unmarked, and a view of another seat", () => {
    const newest = holding(["c50"]);
    const still = [{ events: [drawn("c50")], type: "drawn" as const, durationMs: 0, frames: new Map(), view: holding([]) }];
    expect(marks(drawRevealEntries(still, [drawn("c50")], holding([]), newest))).toEqual([]);
    const other = holding([], { viewer: "p2" });
    const timed = [{ events: [drawn("c50")], type: "drawn" as const, durationMs: 250, frames: new Map(), view: other }];
    expect(marks(drawRevealEntries(timed, [drawn("c50")], other, newest))).toEqual([]);
  });

  it("R10185000 a card in flight takes the first free place", () => {
    expect(freePlace([])).toBe(0);
    expect(freePlace([0, 1])).toBe(2);
    expect(freePlace([1, 2])).toBe(0);
    expect(freePlace([0, 2])).toBe(1);
  });
});
