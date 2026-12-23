// The second half of the sweep over every card look (issue #8902, test/lookSweep.tsx; lookSweep1.test.tsx holds the
// count over both): R2940001, R2942001, R2943001, R2944001, R2725001 and R3015002 on every card offered a look, base and
// Radiant.

import { describe, expect, it } from "vitest";

import { drawSweep, facesIn, registerSweepHooks, testsOfFile } from "../test/lookSweep.tsx";

registerSweepHooks();

describe("every card offered a look draws it once", () => {
  for (const { set, ids } of testsOfFile(1)) {
    it(`R2940001 R2942001 R2943001 R2944001 R2725001 R3015002 every ${set} card ${ids[0] ?? ""} to ${ids.at(-1) ?? ""} draws each look it is offered once, base and Radiant, every face apart`, () => {
      expect(drawSweep(ids)).toBe(facesIn(ids));
    });
  }
});
