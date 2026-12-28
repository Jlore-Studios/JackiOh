// The browser test's page finds each game that test asks for, in the seconds this takes.

import { expect, it } from "vitest";

import { fitted, seedFor } from "./e2eGame.ts";
import type { E2eGame } from "./e2eSeed.ts";

const SEARCH_MS = 60_000;

it.each<E2eGame>(["opening", "late", "whole"])(
  "a seed deals the browser test's %s game",
  (game) => {
    const seed = seedFor(game);
    expect(new URLSearchParams(fitted(`?fits=${game}&skip=2`)).toString()).toBe(`fits=${game}&skip=2&seed=${seed}`);
  },
  SEARCH_MS,
);

it("a query that asks for no game stays as it is", () => {
  expect(fitted("?seed=route&skip=9")).toBe("seed=route&skip=9");
});
