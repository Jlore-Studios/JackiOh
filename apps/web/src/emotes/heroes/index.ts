// What #10040's twelve heroes are drawn with (R10040001, R10040002): their bust and what their rarity buys. The
// first six keep the picture of their card (R641). A rarity is the registry's (`wire/generated/cosmetics.ts`).

import type { ReactElement } from "react";

import type { PortraitId } from "@jackioh/shared";

import type { BustProps } from "../../battlegrounds/portraits/ink.ts";
import { Yates, Zephrys } from "../../battlegrounds/portraits/others.tsx";
import { DrakeBreeder, FreshJack, Jazakus, Jlease, Ky, Silas, Yile, Zoomerbin } from "../../battlegrounds/portraits/people.tsx";
import { COSMETICS } from "../../wire/generated/cosmetics.ts";
import { portraitCosmeticId } from "../portraitCosmetic.ts";
import { Pancake, Wagtoggle } from "./busts.tsx";

export const HERO_BUSTS: Readonly<Partial<Record<PortraitId, (props: BustProps) => ReactElement>>> = {
  silas: Silas,
  zoomerbin: Zoomerbin,
  drakebreeder: DrakeBreeder,
  jazakus: Jazakus,
  jlease: Jlease,
  pancake: Pancake,
  zephrys: Zephrys,
  freshjack: FreshJack,
  yates: Yates,
  wagtoggle: Wagtoggle,
  ky: Ky,
  yile: Yile,
};

export type HeroRarity = (typeof COSMETICS)[number]["rarity"];

export function heroRarity(portrait: PortraitId): HeroRarity {
  const id = portraitCosmeticId(portrait);
  const found = COSMETICS.find((cosmetic) => cosmetic.id === id);
  // `crates/shared/src/cosmetics.rs` holds one registry entry per portrait.
  if (found === undefined) throw new Error(`the cosmetics registry has no ${id}`);
  return found.rarity;
}

/** R10040002: a Legendary or Mythic hero's portrait moves, and the hero has an entrance. */
export function hasEntrance(portrait: PortraitId): boolean {
  const rarity = heroRarity(portrait);
  return rarity === "Legendary" || rarity === "Mythic";
}

/** R10040002: a Mythic hero dresses the plate around it and answers a hit, a win and a loss. */
export function isMythicHero(portrait: PortraitId): boolean {
  return heroRarity(portrait) === "Mythic";
}
