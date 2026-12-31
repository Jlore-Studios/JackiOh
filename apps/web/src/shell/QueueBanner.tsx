// The queue search in the shell's status row (R3728002, R3729001), on every menu screen so a player never loses it.
//
// Rule 7: nothing here is a rule; Cancel is intent and the server still decides.

import { useState, type ReactElement } from "react";

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { FormatBadge } from "../game/FormatPicker.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { dequeue } from "../net/api.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { MODE_LABEL, forgetQueued, markLeaveTooLate, readQueuedFormat, readQueuedSince, useLeaveTooLate, useQueueUnreachable, type WaitingIn } from "../net/liveGame.ts";
import { queueUnreachableWords, useQueueReadout, waitWords } from "../net/queueReadout.ts";
import { t } from "../i18n/i18n.ts";
import { GameBanner } from "../routes/GameBanner.tsx";
import { menuShellTestid } from "./testids.ts";

/** In milliseconds: the clock counts whole seconds. */
export const QUEUE_CLOCK_TICK_MS = 1000;

/** R3729001: `elapsedMs` as minutes and whole seconds, floored and never below zero. */
export function queueClock(elapsedMs: number): string {
  return minuteSecondText(Math.max(0, Math.floor(elapsedMs / MS_PER_SECOND)));
}

/** R3728002, R3729001: this tab's queue search, and the way out of it. */
export function QueueBanner({ mode, token }: { mode: WaitingIn; token: string }): ReactElement {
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
  // The card game's queues alone have a wait to expect.
  const cards = mode === "battlegrounds" ? null : mode;
  const readout = useQueueReadout(token, cards !== null);
  const expected = cards === null ? null : (readout?.expectedWaitSeconds?.[cards] ?? null);
  const tooLate = useLeaveTooLate();
  // R3792000: the follow's wait cannot reach the server; the queue line, the clock and the expected wait stay.
  const unreachable = useQueueUnreachable();

  const onPress = (): void => {
    if (leaving) return;
    setLeaving(true);
    setFailure(null);
    // A refusal keeps the search on screen and says why here, as `/play` words it (`messageOf`).
    attempt(() => dequeue(token, mode))
      .then(
        // R9565000: nothing canceled keeps the search, and the queue follow takes the player to their game.
        (answer) => {
          if (answer.cancelled) forgetQueued();
          else markLeaveTooLate();
        },
        (cause: unknown) => {
          setFailure(messageOf(cause));
        },
      )
      .finally(() => {
        setLeaving(false);
      });
  };
  return (
    <GameBanner
      testId={menuShellTestid.queue}
      title="You're in the queue"
      action={{ label: "Cancel", testId: menuShellTestid.queueLeave, onPress, busy: tooLate }}
      data={{ mode, ...(format === undefined ? {} : { format }) }}
    >
      {cards === null ? t("Looking for Battlegrounds players…") : t("Looking for a {mode} opponent…", { mode: t(MODE_LABEL[cards]) })}{" "}
      <FormatBadge format={format} testid={menuShellTestid.queueFormat} />{" "}
      <span data-testid={menuShellTestid.queueClock}>{queueClock(now - since)}</span>
      {expected === null ? null : (
        <>
          {" · "}
          <span data-testid={menuShellTestid.queueWait}>{waitWords(expected)}</span>
        </>
      )}
      {unreachable ? (
        <>
          {" "}
          <span className="game-banner__failed" data-testid={menuShellTestid.queueUnreachable} role="status">
            {queueUnreachableWords()}
          </span>
        </>
      ) : null}
      {failure === null ? null : (
        <>
          {" "}
          <span className="game-banner__failed" data-testid={menuShellTestid.queueFailed} role="alert">
            {t("Leaving the queue didn't go through.")} {t(failure)}
          </span>
        </>
      )}
    </GameBanner>
  );
}
