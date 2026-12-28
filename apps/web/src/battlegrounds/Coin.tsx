// Gold: a coin, blank in the purse and with its number where it is a price.

import type { ReactElement } from "react";

import { formatNumber } from "../i18n/i18n.ts";

export function Coin({ amount, spent = false }: { amount?: number; spent?: boolean }): ReactElement {
  return (
    <span className="bg-coin" aria-hidden="true" data-spent={spent ? "true" : undefined}>
      <svg viewBox="0 0 24 24">
        <circle className="bg-coin__rim" cx="12" cy="12" r="11" />
        <circle className="bg-coin__face" cx="12" cy="12" r="8.4" />
        {amount === undefined && <path className="bg-coin__mark" d="M12 6.6L17.4 12L12 17.4L6.6 12Z" />}
      </svg>
      {amount !== undefined && <span className="bg-coin__amount">{formatNumber(amount)}</span>}
    </span>
  );
}
