// The connection line under the board, shared by the 1v1 match route and the Duos route (#6968).

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { connectionWords } from "./connectionWords.ts";
import type { ConnectionState } from "./net.ts";

/** The test ids a route stamps on the line: its status words and its two buttons. */
export type ConnectionLineTestids = { status: string; reconnect: string; playHere: string };

/** The connection line: the words for a player, the raw state for tests, a retry while reconnecting and Play here (R3767000) once another tab or device took the seat. `DuosConnection` names the same six states as `ConnectionState`. */
export default function ConnectionLine({
  state,
  onReconnect,
  testids,
}: {
  state: ConnectionState;
  onReconnect: () => void;
  testids: ConnectionLineTestids;
}): ReactElement {
  return (
    <>
      <span data-testid={testids.status} data-connection={state}>
        {connectionWords(state)}
      </span>
      {state === "reconnecting" ? (
        <>
          {" "}
          <button type="button" className="link-button" data-testid={testids.reconnect} onClick={onReconnect}>
            {t("Reconnect now")}
          </button>
        </>
      ) : null}
      {state === "elsewhere" ? (
        <>
          {" "}
          <button type="button" className="link-button" data-testid={testids.playHere} onClick={onReconnect}>
            {t("Play here")}
          </button>
        </>
      ) : null}
    </>
  );
}
