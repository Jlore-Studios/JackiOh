// The head of the shop: who keeps the tavern. #9954 puts a bartender and their speech here; until then a quiet sign with
// the tier's stars hangs in the place, which the bartender keeps under them.

import type { ReactElement } from "react";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { TierStars } from "../TierStars.tsx";
import { bgTestid } from "../testids.ts";

export function TavernKeeper({ tier }: { tier: number }): ReactElement {
  useLocale();
  return (
    <div className="bg-keeper" data-testid={bgTestid.tier} data-tier={tier}>
      <span className="bg-heard">{t("Tier {tier}", { tier: formatNumber(tier) })}</span>
      <svg className="bg-keeper__sign" viewBox="0 0 220 72" preserveAspectRatio="none" aria-hidden="true">
        <path className="bg-keeper__chain" d="M34 0V14M186 0V14" />
        <path className="bg-keeper__board" d="M14 14H206L214 24V60L206 69H14L6 60V24Z" />
        <path className="bg-keeper__grain" d="M16 28H120M140 31H204M16 43H88M104 46H204M16 58H150" />
        <circle className="bg-keeper__nail" cx="34" cy="19" r="3" />
        <circle className="bg-keeper__nail" cx="186" cy="19" r="3" />
      </svg>
      <TierStars tier={tier} />
    </div>
  );
}
