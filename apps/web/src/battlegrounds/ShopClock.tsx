// The phase's clock. The host ends the phase; this only shows how long is left.

import type { ReactElement } from "react";

import { formatClock } from "../game/Clock.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { CLOCK_TICK_MS, CLOCK_URGENT_SECONDS } from "./config.ts";
import { bgTestid } from "./testids.ts";

export function ShopClock({ deadline }: { deadline: number | null }): ReactElement | null {
  useLocale();
  const now = useVisibleNow(CLOCK_TICK_MS, deadline !== null);
  if (deadline === null) return null;
  const left = Math.max(0, deadline - now);
  return (
    <span
      className="bg-clock"
      role="timer"
      aria-label={t("Time left")}
      data-testid={bgTestid.clock}
      data-urgent={left <= CLOCK_URGENT_SECONDS * 1000 ? "true" : undefined}
    >
      <span className="bg-clock__label" aria-hidden="true">
        {t("Time left")}
      </span>{" "}
      {formatClock(left)}
    </span>
  );
}
