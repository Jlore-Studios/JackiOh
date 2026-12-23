// The second half of the sweep over every catalog face (issue #8959, test/faceSweep.tsx; faceSweep1.test.tsx holds the
// count over both): B12, B10, B15, R503, R386, R279 and R277 on every card, base and Radiant.

import { describe, expect, it } from "vitest";

import { drawSweep, facesIn, registerSweepHooks, testsOfFile } from "../test/faceSweep.tsx";

registerSweepHooks();

describe("every catalog card draws its face once", () => {
  for (const { set, ids } of testsOfFile(1)) {
    it(`B12 B10 B15 R503 R386 R279 R277 every ${set} card ${ids[0] ?? ""} to ${ids.at(-1) ?? ""} draws once, base and Radiant, and holds every face rule`, () => {
      expect(drawSweep(ids)).toBe(facesIn(ids));
    });
  }
});
