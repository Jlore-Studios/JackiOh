// The damage one fight dealt (R9952001, R9261001): one telling on the fight's board (`fight/Finale.tsx`) and one
// where there is no board (`FightResult.tsx`) draw it through this count, so a watched fight and a skipped one read
// the same. The sign sits inside the number, which `between.css` draws as a block, and the test id holds the digits
// alone, since "−7" (U+2212) is no number.

import type { ReactElement } from "react";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { bgTestid } from "./testids.ts";

export function DamageCount({ count, landed }: { count: number; landed: boolean }): ReactElement {
  useLocale();
  return (
    <>
      <span className="bg-heard">{t("Damage")}</span>
      <strong>
        {landed && <span aria-hidden="true">−</span>}
        <span data-testid={bgTestid.damage}>{formatNumber(count)}</span>
      </strong>
    </>
  );
}
