// The hand, whole cards: a full one overlaps its cards, and one too long for the window scrolls across.

import type { ReactElement } from "react";

import { handPlace } from "../../game/placeWords.ts";
import { t, useLocale } from "../../i18n/i18n.ts";
import { BgCard } from "../BgCard.tsx";
import { bgTestid } from "../testids.ts";
import { useShop } from "./table.ts";
import "./handRow.css";

export function HandRow(): ReactElement {
  useLocale();
  const { own, carried, targets, fused, press } = useShop();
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
              legal={targets.includes(card.uid)}
              fused={fused.some((made) => made.uid === card.uid)}
              onPick={() => {
                press(card);
              }}
            />
          </li>
        );
      })}
      {own.hand.length === 0 && <li className="bg-heard">{t("Your hand is empty.")}</li>}
    </ul>
  );
}
