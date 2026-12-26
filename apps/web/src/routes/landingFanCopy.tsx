// R9366000: a homescreen fan card with something equipped on it is the viewer's own copy, as in the
// Collection; every other card draws as for any visitor. The wrapper is per card, never the fan, so a card
// with nothing equipped keeps the Full-art cards setting's full art (R1313000). Presentation only (CLAUDE.md
// rule 7). Its own module, not the deck builder's `AsOwnCopy`, which would pull the builder into the entry chunk.

import { useContext, type ReactElement, type ReactNode } from "react";

import type { CardDef } from "@jackioh/shared";

import {
  CARD_SLOT_KINDS,
  DEFAULT_CARD_COSMETICS,
  OwnershipContext,
  readCardPicks,
  useCardPicks,
  type CardOwnership,
  type CardPicks,
} from "../cards/cosmetics.ts";
import { FullArtOwned, OwnCopy, isFullArtCard, ownCopyLook } from "../cards/fullArt.ts";
import { useOwnedCardCosmetics } from "../cards/ownedFullArt.ts";
import { readOwnProficiency, useOwnProficiency } from "../cards/stamps.ts";
import { isFullBleed } from "../cards/versions.ts";
import type { PrintsWords } from "./landingFan.ts";

/**
 * Whether the viewer has something equipped on a card: a foil, finish or border other than its kind's
 * default, a full art or version pick (the normal face is one), or a stamp. Picking "none" is not.
 */
export function hasEquipped(picks: CardPicks, stamp: number | null): boolean {
  return (
    CARD_SLOT_KINDS.some((kind) => picks[kind] !== undefined && picks[kind] !== DEFAULT_CARD_COSMETICS[kind]) ||
    picks.fullArt !== undefined ||
    picks.augments !== undefined ||
    stamp !== null
  );
}

/**
 * What the fan's equipped cards are worn behind: the cosmetics `token`'s account owns where ownership
 * decides (`gated`), `"every"` where it does not; null for no active account and while its ledger is unread,
 * which draws the fan as a visitor's. It shares the session's one `GET /api/cosmetics` (R9365000).
 */
export function useFanOwnership(token: string | null, gated: boolean): CardOwnership | null {
  const read = useOwnedCardCosmetics(token, gated);
  if (token === null) return null;
  return gated ? read : "every";
}

/** One fan card's copy of `defId` below it: the viewer's own where `owned` is known and something is equipped. */
export function FanCopy({
  defId,
  owned,
  children,
}: {
  defId: string;
  owned: CardOwnership | null;
  children?: ReactNode;
}): ReactElement {
  const outer = useContext(OwnershipContext);
  const picks = useCardPicks(defId);
  const stamp = useOwnProficiency(defId)?.stamp ?? null;
  const mine = owned !== null && hasEquipped(picks, stamp);
  // Both providers always, so a pick never changes the tree's shape and remounts the card (R704).
  return (
    <FullArtOwned owned={mine ? owned : outer}>
      <OwnCopy own={mine}>{children}</OwnCopy>
    </FullArtOwned>
  );
}

/**
 * R9366000, R1017002: which full-art cards will print their words on the fan, for the deal. With no session
 * (`holdsAccount` false) none, whatever the device holds. With the ledger unread (`owned` null) any with
 * something equipped, since it may; once read, those whose own copy's look is not full art. Read from the
 * stores at the call, so a swap sees the picks of its moment.
 */
export function fanPrintsWords(owned: CardOwnership | null, holdsAccount: boolean, fullArtOn: boolean): PrintsWords {
  return (def: CardDef) => {
    if (!holdsAccount || !isFullArtCard(def.id)) return false;
    const picks = readCardPicks(def.id);
    if (!hasEquipped(picks, readOwnProficiency(def.id)?.stamp ?? null)) return false;
    return owned === null || !isFullBleed(ownCopyLook(def.id, picks, owned, fullArtOn).version);
  };
}
