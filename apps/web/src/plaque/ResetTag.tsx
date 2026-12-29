// R9987002: when a mode turns over, "Resets in 8h 12m": a tag on its plaque, or a line on its own screen. Components of
// their own, so the clock redraws the words and not the screen they are on.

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

export function ResetLine({ period }: { period: ResetPeriod }): ReactElement {
  return <>{t("Resets in {time}", { time: useTimeToReset(period) })}</>;
}
