// What the tavern sells: its Units, and beside them its spell and its backrow card.

import type { ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";

import { t, useLocale } from "../../i18n/i18n.ts";
import { BgCard } from "../BgCard.tsx";
import { useShop } from "./table.ts";
import "./shopRow.css";
import { TavernShelf } from "./TavernShelf.tsx";

export function ShopRow(): ReactElement {
  useLocale();
  const { own, carried, lit, press } = useShop();
  const { units, spell, backrow, closed, frozen } = own.shop;
  const wares = [spell, backrow].filter((card) => card !== null);
  const cell = (card: BgCardView, kind: "unit" | "ware"): ReactElement => (
    <div key={card.uid} className="bg-cell" data-ware={kind === "ware" ? "true" : undefined} data-bg-drop={`tavern-${String(card.uid)}`}>
      <BgCard
        card={card}
        table
        sold
        selected={carried?.on === "shop" && carried.card.uid === card.uid}
        legal={lit.includes(card.uid)}
        onPick={() => {
          press(card);
        }}
      />
    </div>
  );
  return (
    <TavernShelf
      units={units.length}
      wares={wares.length}
      closed={closed}
      frozen={frozen}
      empty={t("You bought everything here.")}
      drop
      wareCells={wares.map((card) => cell(card, "ware"))}
    >
      {units.map((card) => cell(card, "unit"))}
    </TavernShelf>
  );
}
