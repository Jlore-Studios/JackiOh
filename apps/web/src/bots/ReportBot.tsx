// Report bot (SPEC §9.14, Meeting people; R7862007; #7863): on a finished match's result, beside its other
// actions, when the server marked the other seat `automated`. One press sends `POST
// /api/matches/:matchId/report-bot`; whether it counts (once per match, rate-limited, only the other seat's
// person) is the server's, whose refusal is shown in its words (CLAUDE.md rule 7).

import { useState, type ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { botApiLive, reportBot } from "./api.ts";
import { reportBotTestid } from "./testids.ts";

export type ReportBotProps = {
  token: string;
  matchId: string;
  /** Whether the match has ended. */
  over: boolean;
  /** Whether the server marked the other seat `automated`. */
  opponentAutomated: boolean;
  /** The server's switch; a test passes it. */
  live?: boolean;
  send?: (token: string, matchId: string) => Promise<void>;
};

export function ReportBot({
  token,
  matchId,
  over,
  opponentAutomated,
  live = botApiLive,
  send = reportBot,
}: ReportBotProps): ReactElement | null {
  const [state, setState] = useState<"idle" | "sending" | "done">("idle");
  const [error, setError] = useState<string | null>(null);
  if (!live || !over || !opponentAutomated) return null;
  if (state === "done") {
    return (
      <p className="result-overlay__note" data-testid={reportBotTestid.done} role="status">
        {t("Thanks: the bot was reported.")}
      </p>
    );
  }
  return (
    <>
      <button
        type="button"
        data-testid={reportBotTestid.button}
        disabled={state === "sending"}
        onClick={() => {
          setState("sending");
          setError(null);
          send(token, matchId).then(
            () => {
              setState("done");
            },
            (cause: unknown) => {
              setState("idle");
              setError(messageOf(cause));
            },
          );
        }}
      >
        {t("Report bot")}
      </button>
      {error === null ? null : (
        <p className="result-overlay__note" data-testid={reportBotTestid.error} role="alert">
          {error}
        </p>
      )}
    </>
  );
}
