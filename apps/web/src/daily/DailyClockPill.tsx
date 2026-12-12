// A daily game's clock (#3727): who holds the move and its time left, urgent under `DAILY_URGENT_HOURS`. Rule 7:
// the holds are the server's; in the mulligan both seats hold one, and the viewer's own shows. Result words too,
// for the Daily list's row and an expired game's board (R3934000).

import type { ReactElement } from "react";

import type { PlayerId } from "@jackioh/shared";

import { RESULT_WORD } from "../game/Result.tsx";
import { t } from "../i18n/i18n.ts";
import type { DailyGameSummary } from "../net/daily.ts";
import type { DailyHold } from "../wire/generated/DailyHold.ts";
import { isUrgent, timeLeftText } from "./order.ts";
import { dailyTestid } from "./testids.ts";

import "./daily.css";

export function moveLine(mine: boolean, left: number): string {
  return t(mine ? "Your move · {left}" : "Their move · {left}", { left: timeLeftText(left) });
}

/** The outcome, on time when the move's time ran out. */
export function resultLine(game: DailyGameSummary): string {
  const result = game.result;
  if (result === null) return t("Finished");
  if (result.reason === "disconnect" && result.outcome !== "draw") return result.outcome === "win" ? t("Won on time") : t("Lost on time");
  return t(RESULT_WORD[result.outcome]);
}

export function DailyClockPill({ holds, seat, now }: { holds: readonly DailyHold[]; seat: PlayerId; now: number }): ReactElement | null {
  const mine = holds.find((hold) => hold.player === seat);
  const shown = mine ?? holds[0];
  if (shown === undefined) return null;
  const left = shown.deadline - now;
  return (
    <span
      className="daily-clock"
      data-testid={dailyTestid.clock}
      data-holder={mine === undefined ? "opponent" : "you"}
      data-urgent={isUrgent(left) ? "true" : "false"}
      role="timer"
    >
      {moveLine(mine !== undefined, left)}
    </span>
  );
}
