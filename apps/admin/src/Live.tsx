// #6023 Live: what is in play now (R6023000). `live` wakes the server, so `awake` is asked first, and the
// poll stops once nobody but the dev is on, so the tab never holds an empty server awake.

import { Fragment, useCallback, useEffect, useId, useState, type ReactElement } from "react";

import { messageOf, type AdminApi } from "./api.ts";
import { playersHref } from "./hash.ts";
import { count } from "./count.ts";
import { Paused, usePoll } from "./poll.tsx";
import { when } from "./section.ts";
import { testids } from "./testids.ts";
import { SOCKET_KINDS, type LiveMatch, type LiveReport, type LiveSeat } from "./types.ts";
import { MS_PER_SECOND } from "./wire.ts";

export const LIVE_POLL_MS = 10_000;

export const ASLEEP_TEXT = "The server is asleep: no games, nobody online";
export const NOBODY_TEXT = "Nobody is on. Click to refresh";

const MODE_NAMES: Record<LiveMatch["mode"], string> = {
  ranked: "Ranked",
  casual: "Casual",
  botVsBot: "Bot vs bot",
  duos: "Duos",
};

const SOCKET_NAMES = { social: "Social", match: "Match", watch: "Watch" } as const;

/** No game in play and no socket but the caller's own; `online` counts the caller, so it is not read. */
export function nobodyElse(report: LiveReport): boolean {
  return (
    report.matches.every((entry) => entry.finished) &&
    SOCKET_KINDS.every((kind) => report.sockets[kind] <= report.yourSockets[kind])
  );
}

const seconds = (ms: number): string => `${String(Math.round(ms / MS_PER_SECOND))} s`;

function seatText(seat: LiveSeat): string {
  const name = seat.name === "" ? "Deleted account" : seat.name;
  return seat.kind === "person" ? name : `${name} (${seat.kind === "bot" ? "bot" : "AI"})`;
}

/** A person's name opens the Players tab with it in the search box (#6080); the dev still sends the search. */
function Seat({ seat }: { seat: LiveSeat }): ReactElement {
  if (seat.kind !== "person" || seat.name === "") return <>{seatText(seat)}</>;
  return (
    <a href={playersHref(seat.name)} data-testid={testids.liveSeatPlayer} data-name={seat.name}>
      {seat.name}
    </a>
  );
}

type Look = { kind: "reading" } | { kind: "asleep" } | { kind: "awake" } | { kind: "failed"; message: string };

export function Live({ api }: { api: AdminApi }): ReactElement {
  const ids = useId();
  const [round, setRound] = useState(0);
  const again = useCallback(() => {
    setRound((count) => count + 1);
  }, []);
  return (
    <section data-testid={testids.live} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Live</h2>
      <LiveRound key={round} api={api} again={again} />
    </section>
  );
}

function LiveRound({ api, again }: { api: AdminApi; again: () => void }): ReactElement {
  const [look, setLook] = useState<Look>({ kind: "reading" });
  useEffect(() => {
    let mounted = true;
    api.awake().then(
      (report) => {
        if (mounted) setLook({ kind: report.running ? "awake" : "asleep" });
      },
      (cause: unknown) => {
        if (mounted) setLook({ kind: "failed", message: messageOf(cause) });
      },
    );
    return () => {
      mounted = false;
    };
  }, [api]);

  if (look.kind === "reading") return <p>…</p>;
  if (look.kind === "awake") return <LivePoll api={api} again={again} />;
  return (
    <>
      {look.kind === "asleep" ? (
        <p data-testid={testids.liveAsleep}>{ASLEEP_TEXT}</p>
      ) : (
        <p className="error" data-testid={testids.loadError}>
          {look.message}
        </p>
      )}
      <button type="button" data-testid={testids.liveAgain} onClick={again}>
        Check again
      </button>
    </>
  );
}

function LivePoll({ api, again }: { api: AdminApi; again: () => void }): ReactElement {
  const [report, setReport] = useState<LiveReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const read = useCallback(
    () =>
      api.live().then(
        (answer) => {
          setReport(answer);
          setError(null);
        },
        (cause: unknown) => {
          setError(messageOf(cause));
        },
      ),
    [api],
  );
  const { paused, refresh, stop } = usePoll(read, LIVE_POLL_MS);
  useEffect(() => {
    refresh();
  }, [refresh]);
  const quiet = report !== null && nobodyElse(report);
  useEffect(() => {
    if (quiet) stop();
  }, [quiet, stop]);

  return (
    <>
      {quiet ? (
        <button type="button" data-testid={testids.liveNobody} onClick={again}>
          {NOBODY_TEXT}
        </button>
      ) : paused ? (
        <Paused refresh={refresh} />
      ) : null}
      {error === null ? null : (
        <p className="error" data-testid={testids.loadError}>
          {error}
        </p>
      )}
      {report === null ? <p>…</p> : <LiveView report={report} />}
    </>
  );
}

function LiveView({ report }: { report: LiveReport }): ReactElement {
  return (
    <>
      <dl className="facts">
        <dt>Online</dt>
        <dd data-testid={testids.liveOnline}>{count(report.online)}</dd>
        {SOCKET_KINDS.map((kind) => (
          <Fragment key={kind}>
            <dt>{`${SOCKET_NAMES[kind]} sockets`}</dt>
            <dd data-testid={testids.liveSockets(kind)}>
              {`${count(report.sockets[kind])} (${count(report.yourSockets[kind])} yours)`}
            </dd>
          </Fragment>
        ))}
      </dl>
      <ul>
        {report.queues.map((queue) => (
          <li key={queue.mode} data-testid={testids.liveQueue} data-mode={queue.mode}>
            {`${queue.mode}: ${count(queue.depth)} waiting${
              queue.longestWaitMs === null ? "" : `, the longest ${seconds(queue.longestWaitMs)}`
            }`}
          </li>
        ))}
      </ul>
      <div className="scroll">
        <table>
          <thead>
            <tr>
              <th scope="col">Match</th>
              <th scope="col">Mode</th>
              <th scope="col">Seats</th>
              <th scope="col">Turn</th>
              <th scope="col">Started</th>
              <th scope="col">Last action</th>
              <th scope="col">Watching</th>
              <th scope="col">State</th>
            </tr>
          </thead>
          <tbody>
            {report.matches.map((entry) => (
              <tr
                key={entry.matchId}
                data-testid={testids.liveMatch}
                data-match-id={entry.matchId}
                data-finished={String(entry.finished)}
              >
                <td>
                  <code>{entry.matchId}</code>
                </td>
                <td>{MODE_NAMES[entry.mode]}</td>
                <td data-testid={testids.liveSeats}>
                  {entry.seats.map((seat, index) => (
                    <Fragment key={index}>
                      {index === 0 ? null : ", "}
                      <Seat seat={seat} />
                    </Fragment>
                  ))}
                </td>
                <td>{count(entry.turn)}</td>
                <td>{when(entry.startedAt)}</td>
                <td>{`${seconds(entry.sinceLastActionMs)} ago`}</td>
                <td>{count(entry.watchers)}</td>
                <td>{entry.finished ? "Finished" : "In play"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}
