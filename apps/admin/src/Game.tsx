// R6024000: a game opened from the Live tab, from one seat, as text; no board (README, The one rule).
// R7676000: same for a co-op game.

import { useCallback, useEffect, useState, type ReactElement } from "react";

import { ApiError, messageOf, type AdminApi } from "./api.ts";
import { useAuthLoss } from "./authLoss.ts";
import { count } from "./count.ts";
import { Paused, usePoll } from "./poll.tsx";
import { json } from "./section.ts";
import { testids } from "./testids.ts";
import {
  DUOS_SEATS,
  SEATS,
  isDuosSeat,
  type AnySeat,
  type DuosLiveGame,
  type DuosReplayPage,
  type DuosSeat,
  type DuosView,
  type LiveGame,
  type ReplayPage,
  type SeatView,
} from "./types.ts";
import { MS_PER_SECOND, SPECTATE_DELAY_MS } from "./wire.ts";

/** The live game's poll. */
export const GAME_POLL_MS = 2_000;

export const WAITING_TEXT = `No view yet: a seat's view is shown ${count(SPECTATE_DELAY_MS / MS_PER_SECOND)} s late`;

const NOT_FOUND_STATUS = 404;
// A dev seated in the match gets a 403 from these routes with full access intact (R6024000): text, not a sign-out.
const GAME_FORBIDDEN_IS_LOSS = false;

export type GameKind = "live" | "replay";

/** What a live seat shows of its reads: the last good game, a load error, a missing-game notice. */
export type LiveRead = { answer: LiveGame | DuosLiveGame | null; error: string | null; missing: string | null };

export type LiveOutcome =
  | { kind: "game"; game: LiveGame | DuosLiveGame }
  | { kind: "missing"; message: string }
  | { kind: "failed"; message: string };

export const LIVE_UNREAD: LiveRead = { answer: null, error: null, missing: null };

/**
 * Each answer replaces the last (R6024000): a game clears a missing notice and an error, a missing game
 * clears the view and an error, and any other failure keeps the last good view under its error text.
 */
export function settleLive(prev: LiveRead, outcome: LiveOutcome): LiveRead {
  switch (outcome.kind) {
    case "game":
      return { answer: outcome.game, error: null, missing: null };
    case "missing":
      return { answer: null, error: null, missing: outcome.message };
    case "failed":
      return { answer: prev.answer, error: outcome.message, missing: null };
  }
}

/** What the Live tab opens; R7676000 `seats` holds the seat literals. */
export type Opened = {
  kind: GameKind;
  matchId: string;
  names: readonly string[];
  seats?: readonly AnySeat[];
};

const seatLabel = (seat: AnySeat, name: string | undefined): string =>
  name === undefined || name === "" ? seat.toUpperCase() : `${seat.toUpperCase()}: ${name}`;

export function Game({ api, opened, back }: { api: AdminApi; opened: Opened; back: () => void }): ReactElement {
  const [kind, setKind] = useState<GameKind>(opened.kind);
  const [seats, setSeats] = useState<readonly AnySeat[]>(opened.seats ?? SEATS);
  const [seat, setSeat] = useState<AnySeat>(seats[0] ?? "p1");
  const [round, setRound] = useState(0);
  const openReplay = useCallback(() => {
    setKind("replay");
  }, []);
  const again = useCallback(() => {
    setRound((count) => count + 1);
  }, []);
  // R7676001: an answer without `seats` is an older server's, which offers team A's two.
  const adoptDuosSeats = useCallback((held: readonly DuosSeat[] | undefined) => {
    setSeats(held ?? DUOS_SEATS.slice(0, 2));
    setSeat("a1");
  }, []);
  const duos = isDuosSeat(seat);
  return (
    <div data-testid={testids.game} data-kind={kind} data-match-id={opened.matchId}>
      <button type="button" data-testid={testids.gameBack} onClick={back}>
        Back to the list
      </button>
      <h3>
        {kind === "live" ? "Live game " : "Replay of "}
        <code>{opened.matchId}</code>
      </h3>
      {duos ? (
        <p className="note">A co-op seat's view shows its duel and its teammate's: what its player saw.</p>
      ) : (
        <p className="note">A seat's view shows that seat's hand: what its player saw, and nothing of the other's.</p>
      )}
      <div className="row" role="group" aria-label="Seat">
        {seats.map((each, index) => (
          <button
            key={each}
            type="button"
            data-testid={testids.gameSeat(each)}
            aria-pressed={each === seat}
            onClick={() => {
              setSeat(each);
            }}
          >
            {seatLabel(each, opened.names[index])}
          </button>
        ))}
      </div>
      {kind === "live" ? (
        <LiveSeat
          key={`${seat}-${String(round)}`}
          api={api}
          matchId={opened.matchId}
          seat={seat}
          openReplay={openReplay}
          again={again}
        />
      ) : (
        <ReplaySeat
          key={seat}
          api={api}
          matchId={opened.matchId}
          seat={seat}
          mayFallback={opened.seats === undefined}
          onDuosFallback={adoptDuosSeats}
        />
      )}
    </div>
  );
}

function LiveSeat({
  api,
  matchId,
  seat,
  openReplay,
  again,
}: {
  api: AdminApi;
  matchId: string;
  seat: AnySeat;
  openReplay: () => void;
  again: () => void;
}): ReactElement {
  const [{ answer, error, missing }, setRead] = useState<LiveRead>(LIVE_UNREAD);
  const [lost, setLost] = useState(false);
  const reportAuthLoss = useAuthLoss(GAME_FORBIDDEN_IS_LOSS);
  const read = useCallback(
    () =>
      (isDuosSeat(seat) ? api.liveDuosMatch(matchId, seat) : api.liveMatch(matchId, seat)).then(
        (game) => {
          setRead((prev) => settleLive(prev, { kind: "game", game }));
        },
        (cause: unknown) => {
          if (reportAuthLoss(cause)) setLost(true);
          else if (cause instanceof ApiError && cause.status === NOT_FOUND_STATUS)
            setRead((prev) => settleLive(prev, { kind: "missing", message: cause.message }));
          else setRead((prev) => settleLive(prev, { kind: "failed", message: messageOf(cause) }));
        },
      ),
    [api, matchId, seat, reportAuthLoss],
  );
  const { paused, refresh, stop } = usePoll(read, GAME_POLL_MS);
  useEffect(() => {
    refresh();
  }, [refresh]);
  const ended = answer !== null && answer.view !== null && answer.view.result !== null;
  const over = ended || missing !== null;
  useEffect(() => {
    if (over || lost) stop();
  }, [over, lost, stop]);

  return (
    <>
      {paused && !over ? <Paused refresh={refresh} /> : null}
      {error === null ? null : (
        <p className="error" data-testid={testids.loadError}>
          {error}
        </p>
      )}
      {missing === null ? null : (
        <p data-testid={testids.gameMissing}>{missing}</p>
      )}
      {missing === null ? null : (
        <button type="button" data-testid={testids.gameAgain} onClick={again}>
          Check again
        </button>
      )}
      {over ? (
        <button type="button" data-testid={testids.gameOpenReplay} onClick={openReplay}>
          Open its replay
        </button>
      ) : null}
      {answer === null ? (
        missing === null ? (
          <p>…</p>
        ) : null
      ) : answer.view === null || answer.behindMs === null ? (
        <p data-testid={testids.gameWaiting}>{WAITING_TEXT}</p>
      ) : (
        <>
          <p data-testid={testids.gameBehind}>
            {`${count(Math.round(answer.behindMs / MS_PER_SECOND))} s behind${answer.finished ? ", finished" : ""}`}
          </p>
          {isDuosSeat(seat) ? (
            <DuosViewText view={answer.view as DuosView} />
          ) : (
            <ViewText view={answer.view as SeatView} />
          )}
        </>
      )}
    </>
  );
}

/** One replay step and page, from either game: a co-op step's `turn` is its round. */
type AnyStep = { step: number; turn: number; view: SeatView | DuosView; duos: boolean };
type AnyPage = { from: number; steps: AnyStep[]; total: number };

function ReplaySeat({
  api,
  matchId,
  seat,
  mayFallback,
  onDuosFallback,
}: {
  api: AdminApi;
  matchId: string;
  seat: AnySeat;
  /** R7676001: the replay box retries a 1v1 404 on the co-op route. */
  mayFallback: boolean;
  onDuosFallback: (held: readonly DuosSeat[] | undefined) => void;
}): ReactElement {
  // Page starts read so far: a Glitch swap (R677) can end a page early, so Previous walks back these.
  const [froms, setFroms] = useState<number[]>([0]);
  const from = froms[froms.length - 1] ?? 0;
  const [page, setPage] = useState<AnyPage | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Check again re-reads the page start in hand: it bumps this, never `froms`.
  const [round, setRound] = useState(0);
  const reportAuthLoss = useAuthLoss(GAME_FORBIDDEN_IS_LOSS);
  useEffect(() => {
    let live = true;
    const show =
      (duos: boolean) =>
      (answer: ReplayPage | DuosReplayPage): void => {
        if (!live) return;
        setPage({
          from: answer.from,
          total: answer.total,
          steps: answer.steps.map((step) => ({ step: step.step, turn: step.turn, view: step.view, duos })),
        });
        setError(null);
      };
    const fail = (cause: unknown): void => {
      if (!live || reportAuthLoss(cause)) return;
      setError(messageOf(cause));
    };
    // R7676001: the replay box retries a 1v1 404 on the co-op read from `a1`; anything else surfaces.
    if (isDuosSeat(seat)) {
      api.duosReplay(matchId, seat, from).then(show(true), fail);
    } else {
      api.replay(matchId, seat, from).then(show(false), (cause: unknown) => {
        if (!live || reportAuthLoss(cause)) return;
        if (mayFallback && cause instanceof ApiError && cause.status === NOT_FOUND_STATUS) {
          api.duosReplay(matchId, "a1", from).then(
            (answer) => {
              if (!live) return;
              show(true)(answer);
              onDuosFallback(answer.seats);
            },
            fail,
          );
          return;
        }
        setError(messageOf(cause));
      });
    }
    return () => {
      live = false;
    };
  }, [api, matchId, seat, from, round, reportAuthLoss, mayFallback, onDuosFallback]);

  const shownFrom = page?.from ?? from;
  const next = page === null ? null : page.from + page.steps.length;
  return (
    <>
      {error === null ? null : (
        <>
          <p className="error" data-testid={testids.loadError}>
            {error}
          </p>
          <button
            type="button"
            data-testid={testids.gameReplayAgain}
            onClick={() => {
              setRound((count) => count + 1);
            }}
          >
            Check again
          </button>
        </>
      )}
      <div className="row">
        <button
          type="button"
          data-testid={testids.gamePrevious}
          disabled={froms.length < 2}
          onClick={() => {
            setFroms((list) => list.slice(0, -1));
          }}
        >
          Previous
        </button>
        <button
          type="button"
          data-testid={testids.gameNext}
          // `next === from`: that page is out or failed; a press would stack its start twice.
          disabled={page === null || next === null || next >= page.total || next === from}
          onClick={() => {
            if (next !== null) setFroms((list) => [...list, next]);
          }}
        >
          Next
        </button>
        {page === null ? null : (
          <span>{`Steps ${count(shownFrom)} to ${count(shownFrom + page.steps.length - 1)} of ${count(page.total)}`}</span>
        )}
      </div>
      {page === null ? (
        error === null ? (
          <p>…</p>
        ) : null
      ) : (
        <ol className="stack">
          {page.steps.map((step) => (
            <li key={step.step} data-testid={testids.gameStep} data-step={String(step.step)}>
              <h4>{`Step ${count(step.step)}, ${step.duos ? "round" : "turn"} ${count(step.turn)}`}</h4>
              {step.duos ? (
                <DuosViewText view={step.view as DuosView} />
              ) : (
                <ViewText view={step.view as SeatView} />
              )}
            </li>
          ))}
        </ol>
      )}
    </>
  );
}

/** R7676000: a co-op seat's view as text. */
function DuosViewText({ view }: { view: DuosView }): ReactElement {
  return (
    <div data-testid={testids.gameView} data-viewer={view.seat}>
      <dl className="facts">
        <dt>Seen from</dt>
        <dd>{view.seat}</dd>
        <dt>Round</dt>
        <dd>{count(view.round)}</dd>
        <dt>Result</dt>
        <dd>{view.result === null ? "None yet" : json(view.result)}</dd>
      </dl>
      <details>
        <summary>The whole view</summary>
        <pre className="json">{JSON.stringify(view, null, 2)}</pre>
      </details>
    </div>
  );
}

/** A view as text. */
function ViewText({ view }: { view: SeatView }): ReactElement {
  return (
    <div data-testid={testids.gameView} data-viewer={view.viewer}>
      <dl className="facts">
        <dt>Seen from</dt>
        <dd>{view.viewer}</dd>
        <dt>Turn</dt>
        <dd>{count(view.turn)}</dd>
        <dt>Active seat</dt>
        <dd>{view.active}</dd>
        <dt>Phase</dt>
        <dd>{view.phase}</dd>
        <dt>Result</dt>
        <dd>{view.result === null ? "None yet" : json(view.result)}</dd>
      </dl>
      <ul>
        {view.events.map((event, index) => (
          <li key={index} data-testid={testids.gameEvent}>
            <code className="json">{json(event)}</code>
          </li>
        ))}
      </ul>
      <details>
        <summary>The whole view</summary>
        <pre className="json">{JSON.stringify(view, null, 2)}</pre>
      </details>
    </div>
  );
}
