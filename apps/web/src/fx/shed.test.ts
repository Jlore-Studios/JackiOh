// R3351000: the living game's shared shed level (issue #3351, part of #3330).

import { describe, expect, it } from "vitest";

import {
  resetShedForTests,
  setShedLevel,
  setShedPointer,
  SHED_AURAS,
  SHED_FACES,
  SHED_FULL,
  SHED_LOOPS,
  SHED_MARK,
  SHED_MAX,
  SHED_MOTES,
  SHED_STILL,
  shedAuraScale,
  shedEmissionScale,
  shedLevel,
  shedLoopBudget,
  shedPointer,
  shedStillsBackdrop,
  shedStillsFaces,
  subscribeShed,
} from "./shed.ts";
import { MOTION_LOOP_MAX, MOTION_LOOP_SHED_MAX } from "../cards/constants.ts";

describe("R3351000 the shared shed level", () => {
  it("R3351000 R5390000 the stages run full, loops, still, motes, far auras, faces, and the level starts full", () => {
    resetShedForTests();
    expect(SHED_FULL).toBe(0);
    expect(SHED_LOOPS).toBe(1);
    expect(SHED_STILL).toBe(2);
    expect(SHED_MOTES).toBe(3);
    expect(SHED_AURAS).toBe(4);
    expect(SHED_FACES).toBe(SHED_MAX);
    expect(SHED_MAX).toBe(5);
    expect(shedLevel()).toBe(SHED_FULL);
    resetShedForTests();
  });

  it("R3351000 the level clamps to 0..SHED_MAX and tells its listeners only when it changes", () => {
    resetShedForTests();
    let calls = 0;
    const stop = subscribeShed(() => {
      calls += 1;
    });
    setShedLevel(SHED_LOOPS);
    expect(shedLevel()).toBe(SHED_LOOPS);
    expect(calls).toBe(1);
    setShedLevel(SHED_LOOPS);
    expect(calls).toBe(1);
    setShedLevel(99);
    expect(shedLevel()).toBe(SHED_MAX);
    setShedLevel(-4);
    expect(shedLevel()).toBe(SHED_FULL);
    stop();
    setShedLevel(SHED_STILL);
    expect(calls).toBe(3);
    resetShedForTests();
  });

  it("R3351000 R5390000 the decorations shed first, then motes, then far auras, then the faces past the pointer's own, never backwards", () => {
    expect(shedEmissionScale(SHED_FULL)).toBe(1);
    expect(shedAuraScale(SHED_FULL)).toBe(1);
    expect(shedStillsFaces(SHED_FULL)).toBe(false);
    // R5390000: the loops and still stages touch no mote, aura or face.
    for (const stage of [SHED_LOOPS, SHED_STILL]) {
      expect(shedEmissionScale(stage)).toBe(1);
      expect(shedAuraScale(stage)).toBe(1);
      expect(shedStillsFaces(stage)).toBe(false);
    }
    // The motes stage halves mote emission while auras and faces stay whole.
    expect(shedEmissionScale(SHED_MOTES)).toBeLessThan(1);
    expect(shedAuraScale(SHED_MOTES)).toBe(1);
    expect(shedStillsFaces(SHED_MOTES)).toBe(false);
    // The far auras stage halves aura intensity too while the faces still move.
    expect(shedEmissionScale(SHED_AURAS)).toBeLessThan(1);
    expect(shedAuraScale(SHED_AURAS)).toBeLessThan(1);
    expect(shedStillsFaces(SHED_AURAS)).toBe(false);
    // The faces stage stills the faces past the pointer's own and sheds nothing back.
    expect(shedStillsFaces(SHED_FACES)).toBe(true);
    expect(shedEmissionScale(SHED_MAX)).toBeLessThan(1);
    expect(shedAuraScale(SHED_MAX)).toBeLessThan(1);
  });

  it("R5390000 the loop budget is the whole MOTION_LOOP_MAX, then MOTION_LOOP_SHED_MAX at the loops stage, then none through SHED_MAX", () => {
    expect(shedLoopBudget(SHED_FULL)).toBe(MOTION_LOOP_MAX);
    expect(shedLoopBudget(SHED_LOOPS)).toBe(MOTION_LOOP_SHED_MAX);
    for (let stage = SHED_STILL; stage <= SHED_MAX; stage += 1) expect(shedLoopBudget(stage), `stage ${stage}`).toBe(0);
    // No argument reads the stage the director has shed to.
    resetShedForTests();
    expect(shedLoopBudget()).toBe(MOTION_LOOP_MAX);
    setShedLevel(SHED_LOOPS);
    expect(shedLoopBudget()).toBe(MOTION_LOOP_SHED_MAX);
    setShedLevel(SHED_STILL);
    expect(shedLoopBudget()).toBe(0);
    resetShedForTests();
  });

  it("R8601000 shedStillsBackdrop is false only at SHED_FULL, true from the loops stage through SHED_MAX", () => {
    expect(shedStillsBackdrop(SHED_FULL)).toBe(false);
    for (let stage = SHED_LOOPS; stage <= SHED_MAX; stage += 1) expect(shedStillsBackdrop(stage), `stage ${stage}`).toBe(true);
    // No argument reads the stage the director has shed to.
    resetShedForTests();
    expect(shedStillsBackdrop()).toBe(false);
    setShedLevel(SHED_LOOPS);
    expect(shedStillsBackdrop()).toBe(true);
    setShedLevel(SHED_STILL);
    expect(shedStillsBackdrop()).toBe(true);
    setShedLevel(SHED_FULL);
    expect(shedStillsBackdrop()).toBe(false);
    resetShedForTests();
  });

  it("R5390000 the stage is on the page root as data-fx-shed, follows setShedLevel and is gone after a reset", () => {
    resetShedForTests();
    expect(document.documentElement.hasAttribute(SHED_MARK)).toBe(false);
    setShedLevel(SHED_LOOPS);
    expect(document.documentElement.getAttribute(SHED_MARK)).toBe("1");
    setShedLevel(SHED_MAX);
    expect(document.documentElement.getAttribute(SHED_MARK)).toBe(String(SHED_MAX));
    setShedLevel(SHED_FULL);
    expect(document.documentElement.getAttribute(SHED_MARK)).toBe("0");
    setShedLevel(SHED_STILL);
    resetShedForTests();
    expect(document.documentElement.hasAttribute(SHED_MARK)).toBe(false);
  });

  it("R3351000 the pointer starts unknown and only a move tells the listeners", () => {
    resetShedForTests();
    expect(shedPointer()).toBeNull();
    let calls = 0;
    const stop = subscribeShed(() => {
      calls += 1;
    });
    setShedPointer(null);
    expect(calls).toBe(0);
    setShedPointer({ x: 10, y: 20 });
    expect(shedPointer()).toEqual({ x: 10, y: 20 });
    expect(calls).toBe(1);
    setShedPointer({ x: 10, y: 20 });
    expect(calls).toBe(1);
    setShedPointer(null);
    expect(shedPointer()).toBeNull();
    stop();
    resetShedForTests();
  });
});
