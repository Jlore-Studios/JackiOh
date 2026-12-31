// The hand, whole cards: a full one overlaps its cards, and one too long for the window scrolls across.
// R10443000: an empty hand keeps its place with one card-sized dashed "Hand empty" outline, as the
// duel's hands do (R504): the row keeps a card's height, so selling or playing the last hand card
// moves no other shop row. The outline is no card: nothing plays, drags or targets it.

import type { ReactElement } from "react";

import { HAND_EMPTY_TEXT, handPlace } from "../../game/placeWords.ts";
import { t, useLocale } from "../../i18n/i18n.ts";
import { BgCard } from "../BgCard.tsx";
import { bgTestid } from "../testids.ts";
import { useShop } from "./table.ts";
import "./handRow.css";

export function HandRow(): ReactElement {
  useLocale();
  const { own, carried, lit, fused, press } = useShop();
  return (
    <ul className="bg-hand" aria-label={handPlace("you")} data-testid={bgTestid.hand} data-bg-drop="hand" data-bg-scrolls="">
      {own.hand.map((card) => {
        const selected = carried?.on === "hand" && carried.card.uid === card.uid;
        return (
          <li key={card.uid} data-bg-drop={`hand-${String(card.uid)}`} data-chosen={selected ? "true" : undefined}>
            <BgCard
              card={card}
              own
              selected={selected}
              legal={lit.includes(card.uid)}
              fused={fused.some((made) => made.uid === card.uid)}
              onPick={() => {
                press(card);
              }}
            />
          </li>
        );
      })}
      {own.hand.length === 0 && (
        <>
          <li className="bg-hand-empty" data-testid={bgTestid.handEmpty} aria-hidden="true">
            {t(HAND_EMPTY_TEXT)}
          </li>
          <li className="bg-heard">{t("Your hand is empty.")}</li>
        </>
      )}
    </ul>
  );
}
