// What is said now, a hint or a refusal, and what the chosen card can do.

import type { ReactElement } from "react";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { InspectCardButton } from "../BgCard.tsx";
import { bgEntry } from "../content.ts";
import { castMove } from "../moves.ts";
import { bgTestid } from "../testids.ts";
import { useShop } from "./table.ts";

/** `onAugment` opens the augment pick and `onFind` a find the viewer stepped away from; null when none waits. */
export function ShopBar({ onAugment, onFind }: { onAugment: (() => void) | null; onFind: (() => void) | null }): ReactElement {
  useLocale();
  const { carried, aim, hint, refused, send, make, put } = useShop();
  const said = refused === null ? hint.text : t(refused.text);
  const drawn = refused === null ? hint.drawn : said;
  return (
    <div className="bg-bar">
      <p
        className={drawn === said ? "bg-hint" : "bg-heard"}
        role="status"
        data-testid={refused === null ? bgTestid.hint : bgTestid.refusal}
        data-refused={refused === null ? undefined : "true"}
      >
        {/* A new node each time, so the same refusal twice is read twice. */}
        <span key={refused?.count ?? 0}>{said}</span>
      </p>
      {drawn !== null && drawn !== said && (
        <p className="bg-hint" aria-hidden="true">
          {drawn}
        </p>
      )}
      {carried?.on === "shop" && (
        <button
          type="button"
          className="button-primary"
          data-testid={bgTestid.buy}
          onClick={() => {
            send({ type: "buy", uid: carried.card.uid });
          }}
        >
          {t("Buy ({price} gold)", { price: formatNumber(carried.card.gold) })}
        </button>
      )}
      {carried?.on === "hand" && bgEntry(carried.card.id ?? "")?.kind === "spell" && (
        <button
          type="button"
          className="button-primary"
          data-testid={bgTestid.cast}
          onClick={() => {
            make(castMove(carried.card));
          }}
        >
          {t("Cast")}
        </button>
      )}
      {carried?.card.sells === true && (
        <button
          type="button"
          className="button-secondary"
          data-testid={bgTestid.sell}
          onClick={() => {
            send({ type: "sell", uid: carried.card.uid });
          }}
        >
          {t("Sell ({price} gold)", { price: formatNumber(carried.card.gold) })}
        </button>
      )}
      {carried !== null && <InspectCardButton key={carried.card.uid} card={carried.card} own={carried.on !== "shop"} />}
      {aim !== null && (
        <button type="button" className="button-secondary" data-testid={bgTestid.cancel} onClick={put}>
          {t("Cancel")}
        </button>
      )}
      {onAugment !== null && (
        <button type="button" className="button-primary" data-testid={bgTestid.augmentsOpen} onClick={onAugment}>
          {t("Pick an augment")}
        </button>
      )}
      {onFind !== null && (
        <button type="button" className="button-primary" data-testid={bgTestid.findOpen} onClick={onFind}>
          {t("Pick a card")}
        </button>
      )}
    </div>
  );
}
