// The phase's clock. The host ends the phase; this only shows how long is left.
// R439, R506: its last seconds beat like the match clock's, and R6125000 buzzes once (rule 7:
// presentation only; the deadline still comes from the host).

import type { ReactElement } from "react";

import { useTurnClockAlarm } from "../audio/index.ts";
import { formatClock } from "../game/Clock.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { useRopeBuzz } from "../haptics/ropeBuzz.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { CLOCK_TICK_MS, CLOCK_URGENT_SECONDS } from "./config.ts";
import { bgTestid } from "./testids.ts";

export function ShopClock({ deadline }: { deadline: number | null }): ReactElement | null {
  useLocale();
  const now = useVisibleNow(CLOCK_TICK_MS, deadline !== null);
  // Before the null return (rules of hooks): a null phase resets both memories, so each newly
  // mounted shop phase re-arms its beat and its buzz. The shop is always the viewer's own stake.
  const left = deadline === null ? null : Math.max(0, deadline - now);
  // The page repaints at most once a second while hidden (R506), so the hook schedules on the
  // hidden-tab lookahead then; under jsdom `document` is undefined and the page reads as visible.
  const hidden = typeof document === "undefined" ? false : document.visibilityState === "hidden";
  useTurnClockAlarm(left, deadline !== null, hidden);
  useRopeBuzz(left, deadline !== null);
  if (left === null) return null;
  return (
    <span
      className="bg-clock"
      role="timer"
      aria-label={t("Time left")}
      data-testid={bgTestid.clock}
      data-urgent={left <= CLOCK_URGENT_SECONDS * 1000 ? "true" : undefined}
    >
      {formatClock(left)}
    </span>
  );
}
