// R1955000: a pack opening's reveal equips the cosmetic a slot just granted, writing what the
// Collection's pickers write with no request: the server settled the grant (CLAUDE.md rule 7). A
// portrait is a deck's pick (R641, R1827000), so it has no button. R3015005: a level's Equip wears that one level on
// its card (`writeCardLevel`), and a retired full art's or augment's (granted before #3015) the level it maps to there
// (`levelOfPick`); the wear path decides what is worn. R3335000: a Starship cosmetic is an account pick, as a playmat is.

import type { ReactElement } from "react";

import {
  CARD_SLOT_KINDS,
  DECK_SLOT_KINDS,
  STARSHIP_SLOT_KINDS,
  isCardPicksUnsaved,
  isCosmeticsUnsaved,
  retryCardPicksPersist,
  retryCosmeticsPersist,
  subscribeCardPicksUnsaved,
  subscribeCosmeticsUnsaved,
  useCardPicks,
  useCosmetics,
  writeCardLevel,
  writeCardPick,
  writeCosmetics,
  type CardCosmetics,
  type CardPicks,
  type CardSlotKind,
  type CosmeticId,
  type DeckSlotKind,
  type StarshipSlotKind,
} from "../cards/cosmetics.ts";
import { levelOfPick } from "../cards/versions.ts";
import { t } from "../i18n/i18n.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";
import { COSMETICS } from "../wire/generated/cosmetics.ts";

export type EquipTarget =
  | { store: "card"; cardId: string; kind: CardSlotKind; id: CosmeticId }
  | { store: "level"; cardId: string; id: string }
  | { store: "account"; kind: DeckSlotKind | StarshipSlotKind; id: CosmeticId };

/**
 * What equipping `cosmeticId`, granted on `cardId` (null for an account one), writes: none for a portrait, an unknown id,
 * a per-card one with no card, or a retired one that maps to no level on the card (Signature alone, R3015006).
 */
export function equipTarget(cosmeticId: string, cardId: string | null): EquipTarget | null {
  const found = COSMETICS.find((cosmetic) => cosmetic.id === cosmeticId);
  if (found === undefined) return null;
  const slot = CARD_SLOT_KINDS.find((kind) => kind === found.kind);
  if (slot !== undefined) return cardId === null ? null : { store: "card", cardId, kind: slot, id: found.id };
  if (found.kind === "version" || found.kind === "fullArt" || found.kind === "augment") {
    if (cardId === null) return null;
    const level = levelOfPick(cardId, found.kind === "augment" ? undefined : found.id, found.kind === "augment" ? [found.id] : []);
    return level === null ? null : { store: "level", cardId, id: level };
  }
  const account = [...DECK_SLOT_KINDS, ...STARSHIP_SLOT_KINDS].find((kind) => kind === found.kind);
  return account === undefined ? null : { store: "account", kind: account, id: found.id };
}

function holds(target: EquipTarget, account: CardCosmetics, card: CardPicks): boolean {
  switch (target.store) {
    case "card":
      return card[target.kind] === target.id;
    case "level":
      return levelOfPick(target.cardId, card.fullArt, card.augments) === target.id;
    case "account":
      return account[target.kind] === target.id;
  }
}

function equip(target: EquipTarget): void {
  switch (target.store) {
    case "card":
      writeCardPick(target.cardId, target.kind, target.id);
      return;
    case "level":
      writeCardLevel(target.cardId, target.id);
      return;
    case "account":
      writeCosmetics({ [target.kind]: target.id });
      return;
  }
}

/** A revealed slot's Equip for the cosmetic it granted on `cardId`; nothing for one it cannot equip. */
export default function EquipButton({
  cosmeticId,
  cardId,
  testid,
}: {
  cosmeticId: string;
  cardId: string | null;
  testid: string;
}): ReactElement | null {
  const target = equipTarget(cosmeticId, cardId);
  const account = useCosmetics();
  // An account cosmetic sits on no card: "" is no card's id, so it reads no picks.
  const card = useCardPicks(cardId ?? "");
  // R6984000: the notice when the device refused to keep this equip, with Try again re-running it.
  // The equip writes the account picks for an account kind, else the card's own picks.
  const accountTarget = target !== null && target.store === "account";
  const kept = useKeptNotice({
    subscribe: accountTarget ? subscribeCosmeticsUnsaved : subscribeCardPicksUnsaved,
    isUnsaved: accountTarget ? isCosmeticsUnsaved : isCardPicksUnsaved,
    retryPersist: () => {
      if (accountTarget) retryCosmeticsPersist();
      else retryCardPicksPersist();
    },
    testId: `${testid}-storage-notice`,
    retryTestId: `${testid}-storage-retry`,
  });
  if (target === null) return null;
  const equipped = holds(target, account, card);
  return (
    <>
      <button
        type="button"
        className="pack-slot__equip"
        data-testid={testid}
        disabled={equipped}
        onClick={() => {
          equip(target);
          kept.afterWrite();
        }}
      >
        {equipped ? t("Equipped") : t("Equip")}
      </button>
      {kept.notice}
    </>
  );
}
