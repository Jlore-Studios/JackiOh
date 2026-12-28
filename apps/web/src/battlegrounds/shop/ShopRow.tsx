// What the tavern sells: its Units, and beside them its spell and its backrow card.

import type { CSSProperties, ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";

import { t, useLocale } from "../../i18n/i18n.ts";
import { BgCard } from "../BgCard.tsx";
import { bgTestid } from "../testids.ts";
import { useShop } from "./table.ts";
import "./shopRow.css";

export function ShopRow(): ReactElement {
  useLocale();
  const { own, carried, targets, press } = useShop();
  const { units, spell, backrow, closed, frozen } = own.shop;
  const wares = [spell, backrow].filter((card) => card !== null);
  const cell = (card: BgCardView, kind: "unit" | "ware"): ReactElement => (
    <div key={card.uid} className="bg-cell" data-ware={kind === "ware" ? "true" : undefined} data-bg-drop={`tavern-${String(card.uid)}`}>
      <BgCard
        card={card}
        table
        sold
        selected={carried?.on === "shop" && carried.card.uid === card.uid}
        legal={targets.includes(card.uid)}
        onPick={() => {
          press(card);
        }}
      />
    </div>
  );
  return (
    <section
      className="bg-tavern"
      aria-label={t("Tavern")}
      data-testid={bgTestid.tavern}
      data-bg-drop="tavern"
      data-frozen={frozen ? "true" : undefined}
      style={{ "--bg-units": units.length, "--bg-wares": wares.length } as CSSProperties}
    >
      {units.map((card) => cell(card, "unit"))}
      {/* A phone stands the wares on a line of their own where the Units leave none beside them. */}
      {units.length > 0 && wares.length > 0 && <span className="bg-tavern__gap" data-break={units.length <= 4 ? "true" : undefined} />}
      {wares.map((card) => cell(card, "ware"))}
      {units.length + wares.length === 0 && <p className="bg-empty" data-closed={closed ? "true" : undefined}>{closed ? t("The tavern is closed this round.") : t("You bought everything here.")}</p>}
      {frozen && (
        <svg className="bg-frost" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
          <path d="M0 0H100V3L97 9L94 2L88 4L85 12L82 3L74 2L70 7L66 2L58 4L54 10L51 3L43 2L39 6L35 2L27 4L23 11L20 3L12 2L8 7L5 3L2 13L0 5Z" />
          <path d="M0 100H100V95L96 98L91 94L86 98L77 96L71 99L62 95L55 98L46 96L38 99L30 95L22 98L13 96L6 98L0 93Z" />
        </svg>
      )}
    </section>
  );
}
