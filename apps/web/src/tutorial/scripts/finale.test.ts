// Lesson "finale" (SPEC §9.10; R293, R2205000, R2205001, R2205003, R2434001): testkit.ts's lessonSuite.

import { describe } from "vitest";

import { lessonSuite } from "./testkit.ts";

describe("R293 R2205000 R2205001 R2205003 R2434001 lesson finale", () => {
  // Lesson 5 holds no pool (§9.10), so its random effects draw from every shipped card: issue #6510's balance
  // changes moved the coach's line from 11 turns to 12.
  lessonSuite("finale", { coachTurnsMax: 12, randomRuns: 8 });
});
