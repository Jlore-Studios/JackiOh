// R9987002: the tag on a plaque whose mode turns over, "Resets in 8h 12m". A component of its own, so the clock redraws
// the tag and not the screen it is on.

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { useTimeToReset, type ResetPeriod } from "../resetClock.ts";

import "./plaque.css";

export const RESET_TAG_TESTID = "reset-tag";

export function ResetTag({ period }: { period: ResetPeriod }): ReactElement {
  return (
    <span className="plaque__tag" data-testid={RESET_TAG_TESTID} data-reset={period}>
      {t("Resets in {time}", { time: useTimeToReset(period) })}
    </span>
  );
}
