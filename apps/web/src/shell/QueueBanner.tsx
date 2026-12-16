// The queue search in the shell's status row (R3728002, R3729001), on every menu screen so a player never loses it.
//
// Rule 7: nothing here is a rule; Cancel is intent and the server still decides.

import { useState, type ReactElement } from "react";

import { FormatBadge } from "../game/FormatPicker.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { dequeue, type QueueMode } from "../net/api.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { MODE_LABEL, forgetQueued, readQueuedFormat, readQueuedSince } from "../net/liveGame.ts";
import { useQueueReadout, waitWords } from "../net/queueReadout.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { GameBanner } from "../routes/GameBanner.tsx";
import { menuShellTestid } from "./testids.ts";

/** In milliseconds: the clock counts whole seconds. */
export const QUEUE_CLOCK_TICK_MS = 1000;

/** Unit conversion, not configuration. */
const MS_PER_SECOND = 1000;
const SECONDS_PER_MINUTE = 60;
/** Digits a seconds field is padded to: "1:05". */
const SECONDS_DIGITS = 2;

/** R3729001: `elapsedMs` as minutes and whole seconds, floored and never below zero. */
export function queueClock(elapsedMs: number): string {
  const total = Math.max(0, Math.floor(elapsedMs / MS_PER_SECOND));
  const minutes = Math.floor(total / SECONDS_PER_MINUTE);
  const seconds = total % SECONDS_PER_MINUTE;
  return `${formatNumber(minutes, { useGrouping: false })}:${formatNumber(seconds, { minimumIntegerDigits: SECONDS_DIGITS, useGrouping: false })}`;
}

/** R3728002, R3729001: this tab's queue search, and the way out of it. */
export function QueueBanner({ mode, token }: { mode: QueueMode; token: string }): ReactElement {
  const [leaving, setLeaving] = useState(false);
  // The server's or the transport's words for a refused leave; null while nothing has failed.
  const [failure, setFailure] = useState<string | null>(null);
  // Storage that kept no moment counts from here.
  const [mounted] = useState(() => Date.now());
  // R3205000: this clock holds no ticket, unlike the queue wait on `/play`, so a hidden tab draws nothing.
  const now = useVisibleNow(QUEUE_CLOCK_TICK_MS);
  const since = readQueuedSince() ?? mounted;
  // R6371000: the format this tab queued in; the server names no ticket's, so a Random pick reads "Random format".
  const format = mode === "random" ? readQueuedFormat() : undefined;
  const readout = useQueueReadout(token, true);
  const expected = readout?.expectedWaitSeconds?.[mode] ?? null;

  const onPress = (): void => {
    if (leaving) return;
    setLeaving(true);
    setFailure(null);
    // A refusal keeps the search on screen and says why here, as `/play` words it (`messageOf`).
    attempt(() => dequeue(token))
      .then(forgetQueued, (cause: unknown) => {
        setFailure(messageOf(cause));
      })
      .finally(() => {
        setLeaving(false);
      });
  };
  return (
    <GameBanner
      testId={menuShellTestid.queue}
      title="You're in the queue"
      action={{ label: "Cancel", testId: menuShellTestid.queueLeave, onPress }}
      data={{ mode, ...(format === undefined ? {} : { format }) }}
    >
      {t("Looking for a {mode} opponent…", { mode: t(MODE_LABEL[mode]) })}{" "}
      <FormatBadge format={format} testid={menuShellTestid.queueFormat} />{" "}
      <span data-testid={menuShellTestid.queueClock}>{queueClock(now - since)}</span>
      {expected === null ? null : (
        <>
          {" · "}
          <span data-testid={menuShellTestid.queueWait}>{waitWords(expected)}</span>
        </>
      )}
      {failure === null ? null : (
        <>
          {" "}
          <span className="game-banner__failed" data-testid={menuShellTestid.queueFailed} role="alert">
            {t("Leaving the queue did not go through.")} {t(failure)}
          </span>
        </>
      )}
    </GameBanner>
  );
}
