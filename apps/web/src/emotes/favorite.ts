// R10040000: the account's favorite hero, kept in the `cosmetics` settings group (cards/cosmetics.ts) under `portrait`.
// It stands in wherever a deck has no hero of its own; online the server resolves it again from the account's row.

import type { PortraitId } from "@jackioh/shared";
import { DEFAULT_PORTRAIT, isPortraitId } from "@jackioh/shared";

import { useCosmetics, useOwnsAccountCosmetic, writeCosmetics } from "../cards/cosmetics.ts";
import { portraitCosmeticId, portraitOfCosmetic } from "./portraitCosmetic.ts";

/** The favorite the account picked and owns, else null. */
export function useFavoritePortrait(): PortraitId | null {
  const { portrait } = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  if (portrait === undefined || !owns(portrait)) return null;
  return portraitOfCosmetic(portrait);
}

/** Picks the favorite, or with null picks none. */
export function writeFavoritePortrait(portrait: PortraitId | null): void {
  writeCosmetics({ portrait: portrait === null ? null : portraitCosmeticId(portrait) });
}

/** The hero a deck brings: its own, else the favorite, else the default. */
export function heroOfDeck(own: string | null | undefined, favorite: PortraitId | null): PortraitId {
  return isPortraitId(own) ? own : (favorite ?? DEFAULT_PORTRAIT);
}
