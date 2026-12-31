// R10440001: which board each entry of the queue leaves standing.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { baseView } from "../test/fixtures.ts";
import { createAnimationQueue, showSteps, type AnimationEntry, type AnimationQueue, type BatchContext } from "./animations.ts";
import type { TrailStep } from "./trail.ts";

const hit = (amount: number): GameEvent => ({ type: "damage", sourceId: "s", targetId: "hero-p2", amount, combat: false });
const board = (turn: number): PlayerView => baseView({ turn });
const step = (at: number): TrailStep => ({ at, view: board(100 + at) });

const EVENTS = [hit(1), hit(2), hit(3), hit(4)];
const STEPS = [1, 2, 3, 4].map(step);
const END = board(1);

/** A queue whose timers the test runs, and the turn number of each board it showed. */
function rig(): { queue: AnimationQueue; shown: number[]; entries: AnimationEntry[]; next: () => boolean; settled: () => number } {
  const timers: (() => void)[] = [];
  const shown: number[] = [];
  const entries: AnimationEntry[] = [];
  let settled = 0;
  const queue = createAnimationQueue({
    schedule: (run) => timers.push(run),
    settings: () => ({ speed: 1, motion: "system", intensity: "normal" }),
    onShow: (view) => shown.push(view.turn),
    onSettled: () => {
      settled += 1;
    },
  });
  queue.subscribeSignals((signal) => {
    if (signal.kind === "start") entries.push(signal.entry);
  });
  const next = (): boolean => {
    const run = timers.shift();
    run?.();
    return run !== undefined;
  };
  return { queue, shown, entries, next, settled: () => settled };
}

function play(context: BatchContext | undefined): { entries: AnimationEntry[]; shown: number[] } {
  const { queue, entries, shown, next } = rig();
  queue.enqueue(EVENTS, board(0), context);
  while (next());
  return { entries, shown };
}

describe("R10440001 the board keeps up with the queue", () => {
  it("R10440001 an entry shows the last step no later than the first event still to play", () => {
    const entry = (...events: number[]): AnimationEntry => ({ type: "damage", events: events.map((at) => EVENTS[at] as GameEvent), frames: new Map(), view: END, durationMs: 100 });
    const turns = (entries: AnimationEntry[]): (number | null)[] => showSteps(entries, EVENTS, STEPS, END).map((shown) => shown.show?.turn ?? null);
    expect(turns([entry(0), entry(1), entry(2), entry(3)])).toEqual([101, 102, 103, 1]);
    // The first entry took the last event too: nothing past the second may show until it has played.
    expect(turns([entry(0, 3), entry(1), entry(2)])).toEqual([101, 102, 1]);
    // A beat has no events of its own; the board before it already stands.
    expect(turns([entry(0), entry(), entry(1), entry(2, 3)])).toEqual([101, null, 102, 1]);
    // An entry waiting on an earlier event keeps the board where it is.
    expect(turns([entry(1), entry(0), entry(2, 3)])).toEqual([null, 102, 1]);
  });

  it("R10440001 a batch behind another shows its own final view", () => {
    const { queue, shown, next, settled } = rig();
    queue.enqueue([hit(1)], board(0), { end: board(1) });
    queue.enqueue([hit(2)], board(1), { end: board(2) });
    next();
    expect(shown, "the first view, while the second still plays").toEqual([1]);
    expect(settled()).toBe(0);
    while (next());
    expect(shown).toEqual([1, 2]);
    expect(settled()).toBe(1);
  });

  it("R10440001 a drain shows only the newest view", () => {
    const { queue, shown, next, settled } = rig();
    queue.enqueue(EVENTS, board(0), { steps: STEPS, end: END });
    queue.drain();
    while (next());
    expect(shown).toEqual([]);
    expect(settled(), "which onSettled shows").toBe(1);
  });

  it("R10440001 the steps change no entry's time", () => {
    const timed = (entries: AnimationEntry[]) => entries.map(({ type, events, durationMs }) => ({ type, events, durationMs }));
    const bare = play(undefined);
    const stepped = play({ steps: STEPS, end: END });
    expect(timed(stepped.entries)).toEqual(timed(bare.entries));
    expect(bare.shown).toEqual([]);
    expect(stepped.shown.at(-1)).toBe(END.turn);
  });
});
