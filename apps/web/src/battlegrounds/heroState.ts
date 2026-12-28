// The face a seat's hero wears (R9951000), from what everyone may read of the seat.

import type { BgResult, BgRivalView } from "@jackioh/run";

import type { HeroState } from "./portraits/ink.ts";

/** `last` is the seat's fight of the round just over, left out while a combat has results still to come. */
export function seatState({ place }: Pick<BgRivalView, "place">, last?: BgResult): HeroState {
  if (place !== null) return place === 1 ? "won" : "out";
  return last?.outcome === "lost" && last.damage > 0 ? "hurt" : "idle";
}
