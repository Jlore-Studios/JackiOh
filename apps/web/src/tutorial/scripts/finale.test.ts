// Lesson "finale" (SPEC §9.10; R293, R2205000, R2205001, R2205003, R2434001, R6510014): testkit.ts's lessonSuite.

import { describe } from "vitest";

import { lessonSuite } from "./testkit.ts";

describe("R293 R2205000 R2205001 R2205003 R2434001 R6510014 lesson finale", () => {
  // R6510014: lesson 5 holds no pool, so its random effects draw from every shipped card; 12 turns.
  lessonSuite("finale", { coachTurnsMax: 12, randomRuns: 8 });
});
