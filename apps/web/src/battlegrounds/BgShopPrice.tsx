// A card for sale's price below its face, drawn the same in the shop and in a watched one; the card's label says it.

import type { ReactElement } from "react";

import { Coin } from "./Coin.tsx";

export function BgShopPrice({ amount }: { amount: number }): ReactElement {
  return (
    <span className="bg-price" aria-hidden="true">
      <Coin amount={amount} />
    </span>
  );
}
