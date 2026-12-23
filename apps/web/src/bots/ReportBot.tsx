// Report bot (SPEC §9.14, Meeting people; R7862007; #7863): on a finished match's result, beside its other
// actions, when the server marked the other seat `automated`. One press sends `POST
// /api/matches/:matchId/report-bot`; whether it counts (once per match, rate-limited, only the other seat's
// person) is the server's, whose refusal is shown in its words (CLAUDE.md rule 7). Its one 409 is a match
// already reported, so that answer is the thanks (#8768).
//
// The result panel's actions unmount when the panel folds or the replay opens, so `useReportBot` is called by
// the match route, which stays mounted, and `ReportBot` only draws what it holds.

import { useState, type ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { ApiRequestError } from "../net/api.ts";
import { messageOf } from "../net/errors.ts";
import { botApiLive, reportBot } from "./api.ts";
import { reportBotTestid } from "./testids.ts";

export type BotReport = {
  state: "idle" | "sending" | "done";
  /** The server's refusal of the last press, or null. */
  refusal: string | null;
  press: () => void;
};

type Held = Pick<BotReport, "state" | "refusal"> & { matchId: string };

/** This match's report, held for as long as the caller stays mounted; another match starts with none. */
export function useReportBot(
  token: string,
  matchId: string,
  send: (token: string, matchId: string) => Promise<void> = reportBot,
): BotReport {
  const [held, setHeld] = useState<Held>({ matchId, state: "idle", refusal: null });
  const { state, refusal }: Held = held.matchId === matchId ? held : { matchId, state: "idle", refusal: null };
  return {
    state,
    refusal,
    press: () => {
      setHeld({ matchId, state: "sending", refusal: null });
      // An answer that lands after another match's report took the place is dropped.
      const answered = (next: Held): void => {
        setHeld((was) => (was.matchId === matchId ? next : was));
      };
      send(token, matchId).then(
        () => {
          answered({ matchId, state: "done", refusal: null });
        },
        (cause: unknown) => {
          answered(
            cause instanceof ApiRequestError && cause.status === 409
              ? { matchId, state: "done", refusal: null }
              : { matchId, state: "idle", refusal: messageOf(cause) },
          );
        },
      );
    },
  };
}

export type ReportBotProps = {
  /** Whether the match has ended. */
  over: boolean;
  /** Whether the server marked the other seat `automated`. */
  opponentAutomated: boolean;
  /** The server's switch; a test passes it. */
  live?: boolean;
  report: BotReport;
};

export function ReportBot({ over, opponentAutomated, live = botApiLive, report }: ReportBotProps): ReactElement | null {
  if (!live || !over || !opponentAutomated) return null;
  if (report.state === "done") {
    return (
      <p className="result-overlay__note" data-testid={reportBotTestid.done} role="status">
        {t("Thanks: the bot was reported.")}
      </p>
    );
  }
  return (
    <>
      <button type="button" data-testid={reportBotTestid.button} disabled={report.state === "sending"} onClick={report.press}>
        {t("Report bot")}
      </button>
      {report.refusal === null ? null : (
        <p className="result-overlay__note" data-testid={reportBotTestid.error} role="alert">
          {t(report.refusal)}
        </p>
      )}
    </>
  );
}
