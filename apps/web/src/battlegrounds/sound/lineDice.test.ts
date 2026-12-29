import { describe, expect, it } from "vitest";

import { ATTACK_LINE_CHANCE, PLAY_LINE_CHANCE } from "./config.ts";
import { createLineDice } from "./lineDice.ts";

/** How often of `times` a card of its own each time speaks. */
function share(seed: number, chance: number, times = 4000): number {
  const dice = createLineDice(seed);
  let spoken = 0;
  for (let n = 0; n < times; n += 1) if (dice.wants(`card-${String(n)}`, chance)) spoken += 1;
  return spoken / times;
}

describe("R9967000 whether a card speaks", () => {
  it("R9967000 about a third of plays and a quarter of attacks, whatever the seed", () => {
    for (const seed of [1, 2, 3, 99, 4_000_000_000]) {
      expect(share(seed, PLAY_LINE_CHANCE)).toBeCloseTo(1 / 3, 1);
      expect(share(seed, ATTACK_LINE_CHANCE)).toBeCloseTo(1 / 4, 1);
    }
  });

  it("R9967000 the same seed speaks at the same times", () => {
    const run = (seed: number): boolean[] => {
      const dice = createLineDice(seed);
      return Array.from({ length: 60 }, (_, n) => dice.wants(`card-${String(n)}`, 1 / 3));
    };
    expect(run(7)).toEqual(run(7));
    expect(run(7)).not.toEqual(run(8));
  });

  it("R9967000 never the card that has just spoken, a sure one included, until another has", () => {
    const dice = createLineDice(1);
    dice.said("core-004");
    for (let n = 0; n < 50; n += 1) expect(dice.wants("core-004", 1)).toBe(false);
    expect(dice.wants("core-004", 1, "usually")).toBe(false);
    expect(dice.wants("core-004", 0, "always")).toBe(true);
    dice.said("core-008");
    expect(dice.wants("core-004", 0, "usually")).toBe(true);
  });

  it("R9249053 a rewrite and its original are one card", () => {
    const dice = createLineDice(1);
    // battlegrounds-002 is Ravager as the mode has it.
    dice.said("traininggrounds-009");
    expect(dice.wants("battlegrounds-002", 1)).toBe(false);
  });
});
