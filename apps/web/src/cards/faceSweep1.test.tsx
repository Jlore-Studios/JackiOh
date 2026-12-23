// The first half of the sweep over every catalog face (issue #8959, test/faceSweep.tsx), and the count that shows the
// two halves draw each face once: B12, B10, B15, R503, R386, R279 and R277 on every card, base and Radiant.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { drawSweep, facesIn, registerSweepHooks, testsOfFile } from "../test/faceSweep.tsx";
import { FACES_PER_TEST, SWEEP_FILES } from "../test/lookSweep.tsx";

registerSweepHooks();

describe("every catalog card draws its face once", () => {
  for (const { set, ids } of testsOfFile(0)) {
    it(`B12 B10 B15 R503 R386 R279 R277 every ${set} card ${ids[0] ?? ""} to ${ids.at(-1) ?? ""} draws once, base and Radiant, and holds every face rule`, () => {
      expect(drawSweep(ids)).toBe(facesIn(ids));
    });
  }

  it("R503 the face sweep deals each catalog card once across its files, at most 36 faces a test", () => {
    const tests = Array.from({ length: SWEEP_FILES }, (_, file) => testsOfFile(file)).flat();
    const cards = tests.flatMap((test) => test.ids);
    // The files' lists are disjoint and together hold every card.
    expect(new Set(cards).size).toBe(cards.length);
    expect(new Set(cards)).toEqual(new Set(Object.keys(CATALOG)));
    expect(facesIn(cards)).toBe(2 * Object.keys(CATALOG).length);
    expect(FACES_PER_TEST).toBe(36);
    for (const { ids } of tests) expect(facesIn(ids), ids.join(" ")).toBeLessThanOrEqual(FACES_PER_TEST);
  });
});
