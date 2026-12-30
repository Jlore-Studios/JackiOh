// What the wardrobe (R10043002) hands every tile below it: which of a kind are worn, the presses that wear or mark one, and
// which are new. Outside it a tile wears the one pick, as it did before there were favorites.

import { createContext, useContext } from "react";

import {
  DECK_SLOT_KINDS,
  DEFAULT_CARD_COSMETICS,
  resolveCosmetic,
  useCosmetics,
  useOwnsAccountCosmetic,
  writeCosmetics,
  type DeckSlotKind,
} from "../cards/cosmetics.ts";
import { toggledFavorite, wornFavorites, type FavoriteKind } from "../cards/favorites.ts";

export type WardrobeWear = {
  worn: (kind: FavoriteKind) => readonly string[];
  /** Wears exactly `ids` of `kind`: one every game, or a random one of several. */
  wear: (kind: FavoriteKind, ids: readonly string[]) => void;
  isNew: (id: string) => boolean;
  seen: (id: string) => void;
};

export const WardrobeContext = createContext<WardrobeWear | null>(null);

export type Wearing = {
  worn: readonly string[];
  /** Always this one. */
  only: (id: string) => void;
  /** Marks `id` as a favorite or lets it go; null outside the wardrobe. */
  toggle: ((id: string) => void) | null;
};

export function useWearing(kind: FavoriteKind): Wearing {
  const wardrobe = useContext(WardrobeContext);
  const picks = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  if (wardrobe === null) {
    return {
      worn: wornFavorites(kind, {}, picks, owns),
      only: (id) => {
        writeCosmetics({ [kind]: id });
      },
      toggle: null,
    };
  }
  const worn = wardrobe.worn(kind);
  return {
    worn,
    only: (id) => {
      wardrobe.wear(kind, [id]);
    },
    toggle: (id) => {
      wardrobe.wear(kind, toggledFavorite(kind, worn, id));
    },
  };
}

/** The look each deck slot shows where one alone can be: the pick, or its kind's default where it is not owned. */
export function useShownSlots(): Record<DeckSlotKind, ReturnType<typeof resolveCosmetic>> {
  const picks = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  const shown = { ...DEFAULT_CARD_COSMETICS };
  for (const kind of DECK_SLOT_KINDS) {
    const id = resolveCosmetic(kind, picks[kind]);
    if (owns(id)) shown[kind] = id;
  }
  return shown;
}

/** Whether `id` is new to the account, and what marks it looked at. */
export function useNewMark(): Pick<WardrobeWear, "isNew" | "seen"> {
  const wardrobe = useContext(WardrobeContext);
  return wardrobe ?? { isNew: () => false, seen: () => undefined };
}
