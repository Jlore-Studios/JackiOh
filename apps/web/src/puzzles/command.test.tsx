// #8360: the command menu lists the Puzzles only once they are open, and one chunk draws every screen of them.

import { afterEach, expect, it } from "vitest";

import { paths } from "../net/navigate.ts";
import { chunkAt } from "../routes/chunks.tsx";
import { commandActions } from "../routes/commandEntries.ts";
import { PUZZLES_OPEN, setPuzzlesOpenForTests } from "./config.ts";

const SHIPPED = PUZZLES_OPEN;

afterEach(() => {
  setPuzzlesOpenForTests(SHIPPED);
});

it("#8360 the command menu leads to the hub once the puzzles are open", () => {
  const listed = (): string[] => commandActions().filter(({ path }) => path === paths.puzzles).map(({ label }) => label);
  setPuzzlesOpenForTests(false);
  expect(listed()).toEqual([]);
  setPuzzlesOpenForTests(true);
  expect(listed()).toEqual(["Puzzles"]);
});

it("#8360 the hub, Infinite and the Daily puzzle are one chunk", () => {
  for (const path of [paths.puzzles, `${paths.puzzlesInfinite}?tier=easy`, paths.puzzlesDaily]) expect(chunkAt(path), path).toBe("puzzles");
});
