// Which way to play a screen belongs to, by its path: the one its scene shows (`ModeArt.tsx`).

import { paths } from "../net/navigate.ts";
import type { PlayCardId } from "../routes/playModes.ts";

/** The longest path first where one starts another. A path under one of these is the same mode's. */
const SCENES: readonly (readonly [string, PlayCardId])[] = [
  [paths.battlegrounds, "battlegrounds"],
  [paths.jlards, "jlards"],
  [paths.daily, "daily"],
  [paths.practice, "practice"],
  [paths.dungeon, "dungeon"],
  [paths.tower, "assault"],
  [paths.puzzles, "puzzles"],
  [paths.tutorial, "tutorial"],
];

export function sceneOf(path: string): PlayCardId | null {
  return SCENES.find(([root]) => path === root || path.startsWith(`${root}/`))?.[1] ?? null;
}
