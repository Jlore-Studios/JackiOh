// The time left until a deadline, as the shop and a Rush show it (#10613). It only shows: whoever
// owns the deadline ends the phase, and the alarms are their own.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { secondsLeft } from "./clockUrgency.ts";
import { minuteSecondText } from "./countWords.ts";
import { useVisibleNow } from "./visibleNow.ts";

export function DeadlineCountdown({
  deadline,
  tickMs,
  urgentMs,
  className,
  testid,
  calm,
}: {
  /** On the device's clock: a caller on the server's takes its skew off. Null draws nothing and runs no tick. */
  deadline: number | null;
  tickMs: number;
  urgentMs: number;
  className: string;
  testid: string;
  /** `data-urgent` while not urgent; left out, the attribute is absent. */
  calm?: "false";
}): ReactElement | null {
  useLocale();
  const now = useVisibleNow(tickMs, deadline !== null);
  if (deadline === null) return null;
  const left = deadline - now;
  return (
    <span className={className} role="timer" aria-label={t("Time left")} data-testid={testid} data-urgent={left <= urgentMs ? "true" : calm}>
      <span className={`${className}__label`} aria-hidden="true">
        {t("Time left")}
      </span>{" "}
      <span className={`${className}__value`}>{minuteSecondText(secondsLeft(left))}</span>
    </span>
  );
}
