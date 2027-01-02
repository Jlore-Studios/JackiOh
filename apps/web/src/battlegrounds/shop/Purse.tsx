// The gold left, as coins and a number. A coin spent this round stays as its empty place, so what a buy took is seen.

import { useState, type ReactElement } from "react";

import { formatNumber, useLocale } from "../../i18n/i18n.ts";
import { Coin } from "../Coin.tsx";
import { goldWords } from "../gold.ts";
import { bgConstants } from "../content.ts";
import { bgTestid } from "../testids.ts";
import { useShop } from "./table.ts";

export function Purse(): ReactElement {
  useLocale();
  const { own } = useShop();
  const { goldMax } = bgConstants();
  // The most held this shop: the screen is mounted anew for each round's.
  const [most, setMost] = useState(own.gold);
  if (own.gold > most) setMost(own.gold);
  const places = Math.min(Math.max(most, own.gold), goldMax);
  return (
    <div className="bg-gold">
      <span className="bg-heard" data-testid={bgTestid.gold}>{goldWords(own.gold)}</span>
      <span className="bg-gold__amount" aria-hidden="true">
        <Coin />
        {formatNumber(own.gold)}
      </span>
      <span className="bg-gold__coins" aria-hidden="true">
        {Array.from({ length: places }, (_, index) => (
          <Coin key={index} spent={index >= own.gold} />
        ))}
      </span>
    </div>
  );
}
