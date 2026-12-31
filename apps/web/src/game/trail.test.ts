// R10440000: the boards of `view.trail`, rebuilt from the view back.

import type { GameEvent, PlayerView, ViewStep } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { baseView, emptySide, jlardsView, unit, withEvents } from "../test/fixtures.ts";
import { applyPatch, passingView, stepBy, trailOf } from "./trail.ts";

const healed = (amount: number): GameEvent => ({ type: "healed", targetId: "hero-p1", amount });

const FIRST = unit("p1", { instanceId: "a" });
const SECOND = unit("p1", { instanceId: "b" });

function side(health: number, units: PlayerView["you"]["units"]): PlayerView["you"] {
  const base = emptySide("p1", { units });
  return { ...base, hero: { ...base.hero, health } };
}

const EVENTS = [healed(1), healed(2), healed(3)];
const BEFORE = baseView({ you: side(20, [FIRST, null, null, null, null]) });
const AFTER = withEvents(baseView({ you: side(26, [null, SECOND, null, null, null]), pending: { forYou: false, pendingFor: "p2" } }), [healed(9), ...EVENTS]);

const TRAIL: ViewStep[] = [
  // From the second step back: 23 to 21, and the first Unit still there.
  { at: 2, undo: { within: { you: { within: { hero: { set: { health: 21 } }, units: { set: { "0": FIRST } } } } } } },
  { at: 3, undo: { within: { you: { within: { hero: { set: { health: 23 } }, units: { set: { "1": null } } } } } } },
];

describe("R10440000 a view's trail", () => {
  it("R10440000 rebuilds each step from the final view", () => {
    const steps = trailOf({ ...AFTER, trail: TRAIL }, EVENTS, BEFORE);
    expect(steps.map((step) => step.at), "counted from the first new event").toEqual([1, 2]);
    expect(steps.map((step) => step.view.you.hero.health)).toEqual([21, 23]);
    expect(steps[0]?.view.you.units).toEqual([FIRST, null, null, null, null]);
    expect(steps[1]?.view.you.units).toEqual([null, null, null, null, null]);
    expect(steps[0]?.view.you.units[0], "an unchanged card is the very one on the board").toBe(BEFORE.you.units[0]);
    expect(steps[0]?.view.events[1], "and an event the very one in the view").toBe(EVENTS[0]);
    for (const { view } of steps) {
      expect(view.pending, "a board on the way asks nothing").toBeNull();
      expect("trail" in view).toBe(false);
    }
  });

  it("R10440000 a step without premoves rebuilds from a view that has them", () => {
    const jlards = jlardsView();
    const view: PlayerView = { ...AFTER, jlards: { ...jlards, premoves: [{ type: "endTurn" }] }, trail: [{ at: 2, undo: { within: { jlards: { gone: ["premoves"] } } } }] };
    expect(trailOf(view, EVENTS, BEFORE).map((step) => step.view.jlards)).toEqual([jlards]);
  });

  it("R10440001 a passing board offers no premoves", () => {
    const jlards = jlardsView();
    const view: PlayerView = { ...AFTER, jlards: { ...jlards, premoves: [{ type: "endTurn" }] } };
    const passing = passingView(view);
    expect(passing.jlards).toEqual(jlards);
    expect("premoves" in (passing.jlards ?? {})).toBe(false);
    expect(view.jlards?.premoves, "the view it came from keeps them").toHaveLength(1);
    expect("jlards" in passingView(AFTER), "and a duel gains nothing").toBe(false);
  });

  it("R10440000 a view with no trail has no steps", () => {
    expect(trailOf(AFTER, EVENTS, BEFORE)).toEqual([]);
    expect(trailOf({ ...AFTER, trail: TRAIL }, [], BEFORE), "nor one already seen").toEqual([]);
  });

  it("R10440000 a patch splices a pile, drops a key and leaves its input alone", () => {
    const pile = { graveyard: ["x", "y", "z"], credit: 1 };
    expect(applyPatch(pile, { gone: ["credit"], within: { graveyard: { splice: { at: 1, cut: 2, put: ["w"] } } } })).toEqual({ graveyard: ["x", "w"] });
    expect(pile).toEqual({ graveyard: ["x", "y", "z"], credit: 1 });
  });

  it("R10440000 the step for so many events is the newest they are enough for", () => {
    const steps = [2, 5, 5].map((at, n) => ({ at, view: baseView({ turn: n }) }));
    expect([1, 2, 4, 5, 9].map((events) => stepBy(steps, events)?.view.turn ?? null)).toEqual([null, 0, 0, 2, 2]);
  });
});
