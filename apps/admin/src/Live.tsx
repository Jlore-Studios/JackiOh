// #6023 Live: what is in play now (R6023000). `live` wakes the server, so `awake` is asked first, and the
// poll stops once nobody but the dev is on, so the tab never holds an empty server awake. R6024000: a 1v1
// row's Open, or a finished match's id, opens that game (`Game.tsx`) in place of the list.
import { Fragment, useCallback, useEffect, useId, useState, type ReactElement } from "react";

import { messageOf, type AdminApi } from "./api.ts";
import { useAuthLoss } from "./authLoss.ts";
import { Game, type Opened } from "./Game.tsx";
import { playersHref } from "./hash.ts";
import { count } from "./count.ts";
import { Paused, usePoll } from "./poll.tsx";
import { when } from "./section.ts";
import { testids } from "./testids.ts";
import {
  DUOS_SEATS,
  SEATS,
  SOCKET_KINDS,
  type AnySeat,
  type LiveMatch,
  type LiveReport,
  type LiveSeat,
} from "./types.ts";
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

const SECONDS_PER_MINUTE = 60;
const MINUTES_PER_HOUR = 60;

/** Whole seconds under a minute, whole minutes under an hour, whole hours after: `12 s`, `2 min`, `3 h`. */
const age = (ms: number): string => {
  const secs = Math.round(ms / MS_PER_SECOND);
  if (secs < SECONDS_PER_MINUTE) return `${count(secs)} s`;
  const minutes = Math.floor(secs / SECONDS_PER_MINUTE);
  if (minutes < MINUTES_PER_HOUR) return `${count(minutes)} min`;
  return `${count(Math.floor(minutes / MINUTES_PER_HOUR))} h`;
};

/** How long ago a match last acted: the first second reads `just now`, older ages keep `age()`. */
const since = (ms: number): string => (ms < MS_PER_SECOND ? "just now" : `${age(ms)} ago`);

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

type Open = (opened: Opened) => void;

/** R7676000: the seats an opened row reads: two for 1v1, the people's for co-op. */
const seatsOf = (entry: LiveMatch): readonly AnySeat[] =>
  entry.mode === "duos" ? (entry.seats.length >= 4 ? DUOS_SEATS : DUOS_SEATS.slice(0, 2)) : SEATS;

export function Live({ api }: { api: AdminApi }): ReactElement {
  const ids = useId();
  const [round, setRound] = useState(0);
  const [opened, setOpened] = useState<Opened | null>(null);
  const [replayId, setReplayId] = useState("");
  const again = useCallback(() => {
    setRound((count) => count + 1);
  }, []);
  // Back asks awake again.
  const back = useCallback(() => {
    setOpened(null);
    setRound((count) => count + 1);
  }, []);
  const open = useCallback<Open>((game) => {
    setOpened(game);
  }, []);
  return (
    <section data-testid={testids.live} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Live</h2>
      {opened === null ? (
        <>
          <form
            className="row"
            onSubmit={(event) => {
              event.preventDefault();
              const matchId = replayId.trim();
              // Enter submits past the disabled Open button: a blank id opens nothing.
              if (matchId === "") return;
              open({ kind: "replay", matchId, names: [] });
            }}
          >
            <label htmlFor={`${ids}-replay`}>A finished 1v1 match's id</label>
            <input
              id={`${ids}-replay`}
              data-testid={testids.replayId}
              value={replayId}
              onChange={(event) => {
                setReplayId(event.target.value);
              }}
            />
            <button type="submit" data-testid={testids.replayOpen} disabled={replayId.trim() === ""}>
              Open its replay
            </button>
          </form>
          <LiveRound key={round} api={api} again={again} open={open} />
        </>
      ) : (
        <Game api={api} opened={opened} back={back} />
      )}
    </section>
  );
}

function LiveRound({ api, again, open }: { api: AdminApi; again: () => void; open: Open }): ReactElement {
  const [look, setLook] = useState<Look>({ kind: "reading" });
  const reportAuthLoss = useAuthLoss();
  useEffect(() => {
    let mounted = true;
    api.awake().then(
      (report) => {
        if (mounted) setLook({ kind: report.running ? "awake" : "asleep" });
      },
      (cause: unknown) => {
        if (!mounted || reportAuthLoss(cause)) return;
        setLook({ kind: "failed", message: messageOf(cause) });
      },
    );
    return () => {
      mounted = false;
    };
  }, [api, reportAuthLoss]);

  if (look.kind === "reading") return <p>…</p>;
  if (look.kind === "awake") return <LivePoll api={api} again={again} open={open} />;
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

function LivePoll({ api, again, open }: { api: AdminApi; again: () => void; open: Open }): ReactElement {
  const [report, setReport] = useState<LiveReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [lost, setLost] = useState(false);
  const reportAuthLoss = useAuthLoss();
  const read = useCallback(
    () =>
      api.live().then(
        (answer) => {
          setReport(answer);
          setError(null);
        },
        (cause: unknown) => {
          if (reportAuthLoss(cause)) setLost(true);
          else setError(messageOf(cause));
        },
      ),
    [api, reportAuthLoss],
  );
  const { paused, refresh, stop } = usePoll(read, LIVE_POLL_MS);
  useEffect(() => {
    refresh();
  }, [refresh]);
  const quiet = report !== null && nobodyElse(report);
  useEffect(() => {
    if (quiet || lost) stop();
  }, [quiet, lost, stop]);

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
      {report === null ? <p>…</p> : <LiveView report={report} open={open} />}
    </>
  );
}

function LiveView({ report, open }: { report: LiveReport; open: Open }): ReactElement {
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
              queue.longestWaitMs === null ? "" : `, the longest ${age(queue.longestWaitMs)}`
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
              <th scope="col">Open</th>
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
                <td>{since(entry.sinceLastActionMs)}</td>
                <td>{count(entry.watchers)}</td>
                <td>{entry.finished ? "Finished" : "In play"}</td>
                <td>
                  <button
                    type="button"
                    data-testid={testids.liveOpen}
                    onClick={() => {
                      open({
                        kind: "live",
                        matchId: entry.matchId,
                        names: entry.seats.map(seatText),
                        seats: seatsOf(entry),
                      });
                    }}
                  >
                    Open
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}
