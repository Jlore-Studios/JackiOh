// R10040002: the face a Mythic hero wears, read from what the board already draws: the animation marked on the hero
// now, and the view's result. It adds no event and waits for nothing.

import type { GameEventType, PlayerView, PortraitId } from "@jackioh/shared";

import type { HeroState } from "../../battlegrounds/portraits/ink.ts";
import { isMythicHero } from "./index.ts";

/** The animations on a hero that are a hit to it. */
const HITS: ReadonlySet<GameEventType> = new Set<GameEventType>(["damage", "healthLost"]);

export function heroMood(
  portrait: PortraitId,
  animating: GameEventType | undefined,
  result: PlayerView["result"],
  seat: PlayerView["viewer"],
): HeroState {
  if (!isMythicHero(portrait)) return "idle";
  // The killing blow shows as a hit first: the result's face waits for its animation, which plays either way.
  if (animating !== undefined && HITS.has(animating)) return "hurt";
  if (result === null || result.winner === "draw") return "idle";
  return result.winner === seat ? "won" : "out";
}
