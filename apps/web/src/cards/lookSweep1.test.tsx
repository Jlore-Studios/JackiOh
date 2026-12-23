// The first half of the sweep over every card look (issue #8902, test/lookSweep.tsx), and the count that shows the two
// halves draw each face once: R2940001, R2942001, R2943001, R2944001, R2725001 and R3015002 on every card offered a
// look, base and Radiant.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { FACES_PER_TEST, LEVELS, SWEEP_FILES, drawSweep, facesIn, registerSweepHooks, testsOfFile } from "../test/lookSweep.tsx";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";

registerSweepHooks();

describe("every card offered a look draws it once", () => {
  for (const { set, ids } of testsOfFile(0)) {
    it(`R2940001 R2942001 R2943001 R2944001 R2725001 R3015002 every ${set} card ${ids[0] ?? ""} to ${ids.at(-1) ?? ""} draws each look it is offered once, base and Radiant, every face apart`, () => {
      expect(drawSweep(ids)).toBe(facesIn(ids));
    });
  }

  it("R2725001 the look sweep draws each card, face and offered level once across its files, at most 36 faces a test", () => {
    const tests = Array.from({ length: SWEEP_FILES }, (_, file) => testsOfFile(file)).flat();
    const cards = tests.flatMap((test) => test.ids);
    const offered = new Set(LEVELS.flatMap((level) => COSMETIC_OFFERS[level] ?? []));
    expect(offered.size).toBeGreaterThan(0);
    for (const id of offered) expect(CATALOG[id], id).toBeDefined();
    // The files' lists are disjoint and together hold every card offered a level.
    expect(new Set(cards).size).toBe(cards.length);
    expect(new Set(cards)).toEqual(offered);
    // Each card's normal face and each level on its offer lists, base and Radiant, and no more.
    const levels = LEVELS.reduce((sum, level) => sum + (COSMETIC_OFFERS[level]?.length ?? 0), 0);
    expect(facesIn(cards)).toBe(2 * (offered.size + levels));
    expect(FACES_PER_TEST).toBe(36);
    for (const { ids } of tests) expect(facesIn(ids), ids.join(" ")).toBeLessThanOrEqual(FACES_PER_TEST);
  });
});
