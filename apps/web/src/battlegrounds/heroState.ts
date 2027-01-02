// The face a seat's hero wears (R9951000), from what everyone may read of the seat.

import type { BgResult, BgRivalView } from "@jackioh/run";

import { formatNumber, t } from "../i18n/i18n.ts";
import type { HeroState } from "./portraits/ink.ts";

/** `last` is the seat's fight of the round just over, left out while a combat has results still to come. */
export function seatState({ place }: Pick<BgRivalView, "place">, last?: BgResult): HeroState {
  if (place !== null) return place === 1 ? "won" : "out";
  return last?.outcome === "lost" && last.damage > 0 ? "hurt" : "idle";
}

/** R10354005: a hero who is out has 0 Health to a reader, however far below it the last hit went, which decides the place. */
export const readHealth = (health: number): string => formatNumber(Math.max(0, health));

/** A hero's Armor in words, where it is read without the Health. */
export const armorWords = (armor: number): string => t("{armor} Armor", { armor: formatNumber(armor) });

/** A hero's Health and Armor in words, the Health as `readHealth` reads it. */
export const vitalsWords = (health: number, armor: number): string =>
  t("{health} Health, {armor} Armor", { health: readHealth(health), armor: formatNumber(armor) });
