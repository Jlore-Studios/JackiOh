// The time left to answer an open engine prompt, in its dialog: the scrim covers the control bar's clock.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { minuteSecondText } from "./countWords.ts";
import { defaultMonotonic } from "./Clock.tsx";
import { useVisibleNow } from "./visibleNow.ts";

const TICK_MS = 1000;

/** The dialog's one Time-left readout: its label plus a whole-seconds value. The callers keep their own element, testid and quantity. */
export function PromptClockWords({ seconds }: { seconds: number }): ReactElement {
  return (
    <>
      <span className="prompt-clock__label" aria-hidden="true">
        {t("Time left")}
      </span>{" "}
      {minuteSecondText(seconds)}
    </>
  );
}

/** `endsAt` is on this tab's monotonic clock, as the match clock is, never the wall clock; without one, nothing. */
export function PromptCountdown({ endsAt }: { endsAt: number | null | undefined }): ReactElement | null {
  useLocale();
  const running = endsAt !== undefined && endsAt !== null;
  // For its repaint alone: the wall-clock time it returns is not the server's.
  useVisibleNow(TICK_MS, running);
  if (!running) return null;
  return (
    <p className="prompt-clock" data-testid="prompt-countdown" role="timer" aria-label={t("Time left")}>
      <PromptClockWords seconds={Math.max(0, Math.ceil((endsAt - defaultMonotonic()) / 1000))} />
    </p>
  );
}
