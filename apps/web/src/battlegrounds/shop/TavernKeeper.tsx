// The head of the shop: the bartender (#9954), and beside them the tavern's sign with the tier's stars. What they say is
// drawn over the sign, the one thing here that is neither pressed nor read to choose a card.

import type { ReactElement } from "react";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { TierStars } from "../TierStars.tsx";
import { Bartender } from "../bartender/Bartender.tsx";
import { bgTestid } from "../testids.ts";

export function TavernKeeper({ tier }: { tier: number }): ReactElement {
  useLocale();
  return (
    <div className="bg-keeper" data-testid={bgTestid.tier} data-tier={tier}>
      <span className="bg-heard">{t("Tier {tier}", { tier: formatNumber(tier) })}</span>
      <Bartender />
      <div className="bg-keeper__sign">
        <svg viewBox="0 0 220 72" preserveAspectRatio="none" aria-hidden="true">
          <path className="bg-keeper__chain" d="M34 0V14M186 0V14" />
          <path className="bg-keeper__board" d="M14 14H206L214 24V60L206 69H14L6 60V24Z" />
          <path className="bg-keeper__grain" d="M16 28H120M140 31H204M16 43H88M104 46H204M16 58H150" />
          <circle className="bg-keeper__nail" cx="34" cy="19" r="3" />
          <circle className="bg-keeper__nail" cx="186" cy="19" r="3" />
        </svg>
        <TierStars tier={tier} />
      </div>
    </div>
  );
}
