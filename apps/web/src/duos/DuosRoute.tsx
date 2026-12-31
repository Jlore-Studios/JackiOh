// `/duos/<matchId>` (#936 S8, B61–B64): the networked co-op board over `/ws/duos`. As `/match/<id>`
// (routes/match.tsx), intent in and views out: it renders the server's `DuosView` and `legal` (`socket.ts`)
// through `DuosBoard` and sends what the board reports straight back (rule 7). The catalog is the shipped
// one (together/catalog.ts), so cards wear their names from the first render; the provider always renders,
// so the board never remounts. "Watch the replay" (#965, §13.9) swaps in `DuosReplay.tsx`. Each renewal of
// the gate's bearer goes to the socket (R194, R1115000); the gate keys the route by provider session.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactElement } from "react";

import type { ActionBody } from "@jackioh/shared";
import { DISCONNECT_GRACE_SECONDS, SERIES_POLL_SECONDS } from "@jackioh/server-config";

import { BoardScopeContext } from "../audio/boardScope.ts";
import { getAudioEngine, useTurnClockAlarm } from "../audio/index.ts";
import { useAlarmScope } from "../audio/useAlarmScope.ts";
import { CatalogContext } from "../game/catalog.ts";
import { holdsSeat, useFrameFor, useReducedMotion, useSeatFrame } from "../game/Clock.tsx";
import { MS_PER_SECOND, TURN_CLOCK_FINAL_MS, TURN_CLOCK_LEAD_MS } from "../game/clockConstants.ts";
import { urgencyLevelFor } from "../game/clockUrgency.ts";
import ConfirmLeaveMatch from "../game/ConfirmLeaveMatch.tsx";
import ConnectionLine, { type ConnectionLineTestids } from "../game/ConnectionLine.tsx";
import { connectionWords, watchersWords } from "../game/connectionWords.ts";
import { awaitsYou, installDevHandle, pollWhileVisible, remainingMs, viewDerivedState } from "../game/net.ts";
import { readPlayLean } from "../game/playLean.ts";
import { useScreenAwake } from "../game/screenAwake.ts";
import { useRopeBuzz } from "../haptics/ropeBuzz.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { Loading, SITE_NAME, ShellPanel, documentTitleFor } from "../main.tsx";
import { BackLayer } from "../net/backLayers.ts";
import { getDuosAgain, offerDuosAgain, type DuosAgainStatus } from "../net/duos.ts";
import { registerTitleOverride } from "../net/head.ts";
import { navigate, paths, useLeaveGuard } from "../net/navigate.ts";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { useSetting } from "../settings/index.ts";
import { useSideline } from "../sideline/useSideline.ts";
import { useCatalogLookup } from "../together/catalog.ts";
import type { DuosSeat } from "../wire/generated/DuosSeat.ts";
import { DUOS_ALARM_TICK_MS, DUOS_CLOCK_TICK_MS } from "./config.ts";
import { DuosChromeContext, type DuosChrome, type DuosPlayAgain } from "./context.ts";
import { DuosBoard } from "./DuosBoard.tsx";
import DuosReplay from "./DuosReplay.tsx";
import { duelOf, teammateOf } from "./seats.ts";
import { useDuosMatch, type DuosClockReading } from "./socket.ts";
import { duosTestid } from "./testids.ts";
import { messageOf } from "../net/errors.ts";

const DEV_ONLY = import.meta.env.MODE !== "production";

/** The test ids the shared connection line carries on this route. */
const CONNECTION_TESTIDS: ConnectionLineTestids = {
  status: duosTestid.connection,
  reconnect: duosTestid.reconnect,
  playHere: duosTestid.playHere,
};

/**
 * The milliseconds left on the round clock's deadline, re-read every `everyMs`; null without one, and
 * the tick stops at zero.
 */
function useRoundLeft(clock: DuosClockReading | null, everyMs: number = DUOS_CLOCK_TICK_MS): number | null {
  const [, setTick] = useState(0);
  const deadline = clock?.roundDeadline ?? null;
  const left = clock === null ? null : remainingMs(deadline, clock);
  const done = left !== null && left <= 0;
  useEffect(() => {
    if (deadline === null || done) return undefined;
    const timer = window.setInterval(() => {
      setTick((count) => count + 1);
    }, everyMs);
    return () => {
      window.clearInterval(timer);
    };
  }, [deadline, done, everyMs]);
  return left;
}

/**
 * The round alarm's reading of the round clock: the display's pace outside the warning, the fast pace
 * inside it (R439, R506). No beat is scheduled out there, while a 1 s cadence in here skips beats on
 * an off-second deadline; the lead starts the fast pace before the first beat, as the match clock's does.
 */
function useRoundAlarmLeft(clock: DuosClockReading | null): number | null {
  const probe = clock === null ? null : remainingMs(clock.roundDeadline, clock);
  const everyMs =
    probe !== null && probe <= TURN_CLOCK_FINAL_MS + TURN_CLOCK_LEAD_MS ? DUOS_ALARM_TICK_MS : DUOS_CLOCK_TICK_MS;
  return useRoundLeft(clock, everyMs);
}

/** R6428000: ms left on the teammate's disconnect grace; null without one, and the tick stops at zero. Only the teammate's seat key is read (§13.8). */
function useTeammateGraceLeft(clock: DuosClockReading | null, seat: DuosSeat | null): number | null {
  const [, setTick] = useState(0);
  const deadline = clock === null || seat === null ? null : clock.graceDeadlines[teammateOf(seat)];
  const left = clock === null ? null : remainingMs(deadline, clock);
  const done = left !== null && left <= 0;
  useEffect(() => {
    if (deadline === null || done) return undefined;
    const timer = window.setInterval(() => {
      setTick((count) => count + 1);
    }, DUOS_CLOCK_TICK_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [deadline, done]);
  return left;
}

/** B38: the round clock beside End turn while a round runs on one. R6224000: R439's last 30 seconds read
 * (`data-urgency`) on every seat that sees it, as 1v1's turn clock does. */
function RoundClock({ clock }: { clock: DuosClockReading | null }): ReactElement | null {
  const left = useRoundLeft(clock);
  const reduced = useReducedMotion();
  if (left === null) return null;
  const seconds = Math.ceil(left / MS_PER_SECOND);
  return (
    <span
      className="clock turn-mechanism-clock duos-clock"
      data-testid={duosTestid.clock}
      data-ms={Math.round(left)}
      data-urgency={urgencyLevelFor(left)}
      data-motion={reduced ? "reduced" : "full"}
      title={t("Time left in this round")}
    >
      <span key={seconds} className="duos-clock-digits">
        {minuteSecondText(seconds)}
      </span>
    </span>
  );
}

/** R6224000: the round clock's beats and buzz, fed by the ms left and gated as `RoundAlarm` says. */
function RoundBeats({ left, waiting, running }: { left: number | null; waiting: boolean; running: boolean }): null {
  // The page repaints at most once a second while hidden (R506); under jsdom `document` is undefined or visible.
  const hidden = typeof document === "undefined" ? false : document.visibilityState === "hidden";
  useTurnClockAlarm(left, waiting, hidden);
  useRopeBuzz(left, running);
  return null;
}

/**
 * R6224000: the co-op round clock's alarm (R439, R506, R4562000, R268) and buzz (R6125000). It sits above the
 * board, not in `RoundClock`, since the portal hands the clock to the showing duel and a flip remounts that
 * `Game`; here its memory survives the flip, so no second falls twice. Owns its audio scope (R5633000).
 * `waiting`: the game waits on the viewer's seat (mulligan, running turn, held prompt); `running`: that
 * seat's own running round alone. Renders nothing.
 */
function RoundAlarm({
  clock,
  waiting,
  running,
}: {
  clock: DuosClockReading | null;
  waiting: boolean;
  running: boolean;
}): ReactElement {
  const left = useRoundAlarmLeft(clock);
  const scope = useAlarmScope();
  return (
    <BoardScopeContext.Provider value={scope}>
      <RoundBeats left={left} waiting={waiting} running={running} />
    </BoardScopeContext.Provider>
  );
}

function goToMatch(matchId: string): void {
  navigate(paths.duos(matchId), { force: true });
}

/** R2092000: this seat's Play again offer and both seats' status, read every SERIES_POLL_SECONDS while the result
 * is up or its replay open (#6331). Held above the panel, so the #1755 fold keeps it. */
function usePlayAgain(matchId: string, reading: boolean): DuosPlayAgain {
  const [status, setStatus] = useState<DuosAgainStatus | null>(null);
  const [offering, setOffering] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const inFlight = useRef(false);

  useEffect(() => {
    if (!reading) return undefined;
    let canceled = false;
    let out = false; // one read at a time, as Rematch.tsx's
    const read = (): void => {
      if (out) return;
      out = true;
      getDuosAgain(matchId)
        .then(
          (answer) => {
            if (canceled) return;
            setStatus(answer);
            if (answer.matchId !== null) goToMatch(answer.matchId);
          },
          () => undefined,
        )
        .finally(() => {
          out = false;
        });
    };
    read();
    // R3205000: a hidden tab reads nothing, and reads once when it shows again.
    const stopPolling = pollWhileVisible(read, SERIES_POLL_SECONDS * MS_PER_SECOND);
    return () => {
      canceled = true;
      stopPolling();
    };
  }, [matchId, reading]);

  const offer = useCallback((): void => {
    if (inFlight.current) return;
    inFlight.current = true;
    setOffering(true);
    setRefusal(null);
    void (async (): Promise<void> => {
      try {
        const answer = await offerDuosAgain(matchId, readPlayLean());
        if (answer.matchId !== null) {
          goToMatch(answer.matchId);
          return;
        }
        // No match yet: read whether the offer stands, as Rematch.tsx does.
        const fresh = await getDuosAgain(matchId).catch(() => null);
        if (fresh === null) return;
        setStatus(fresh);
        if (fresh.matchId !== null) goToMatch(fresh.matchId);
      } catch (cause) {
        setRefusal(messageOf(cause));
      } finally {
        inFlight.current = false;
        setOffering(false);
      }
    })();
  }, [matchId]);

  return useMemo(() => ({ status, offering, refusal, offer }), [status, offering, refusal, offer]);
}

export function DuosRoute({ matchId, token }: { matchId: string; token: string }): ReactElement {
  const locale = useLocale();
  const match = useDuosMatch({ matchId, token });
  // The shipped catalog's names (§9.4); a card it lacks shows its def id, never a guessed name.
  const lookup = useCatalogLookup();
  // #965: the result's replay is open. Above the early returns, which a hook may not follow.
  const [watching, setWatching] = useState(false);
  // R6234000: one result-sting key per match id, held on the route (mounted across the replay swap), so the
  // board's remount on Back does not sound it twice. Apart from the music key, which restarts on Back (R4606000).
  const stingKey = useMemo(() => ({ matchId }), [matchId]);
  // R7243000: a screen another device took the seat from reads no Play again status, so it follows none into a new
  // game (its socket would take that game's seat); Play here brings the read back.
  const playAgain = usePlayAgain(
    matchId,
    match.view !== null && match.view.result !== null && match.connection !== "elsewhere",
  );

  // BUILD M5-T3's `window.__jackioh` outside production: the own duel's view-derived state, which the shared
  // Cypress commands read, and a duel move's dispatch.
  const latest = useRef(match);
  useLayoutEffect(() => {
    latest.current = match;
  });
  useEffect(
    () =>
      installDevHandle({
        get state() {
          const view = latest.current.view;
          return view === null ? null : viewDerivedState(view.own);
        },
        get seed() {
          // The server never sends the seed (§9.1, §9.3).
          return "";
        },
        get seat() {
          return latest.current.view?.own.viewer ?? null;
        },
        dispatch: (action) => {
          // The server stamps the authenticated seat.
          const { playerId: _seat, ...rest } = action;
          const body = rest as ActionBody;
          latest.current.send(body.type === "concede" ? { kind: "concede" } : { kind: "duel", body });
        },
      }),
    [],
  );

  const view = match.view;
  const slot = view === null ? 0 : duelOf(view.seat);
  // R6224000: a clock frame older than the view's round is not read: the server pushes the view, then its clock.
  // R8492000: a tab that does not hold the seat (another device took it, the server refused or called off the
  // match) reads no clock: no round clock, no alarm, no "Your turn".
  const held = holdsSeat(match.connection);
  const clock = useFrameFor(
    useSeatFrame(match.clock, held),
    view === null || view.result !== null ? null : String(view.round),
  );
  // #1792: the tab says when the game waits on the seat: a prompt it holds (its mulligan's too), even after
  // its turn ended (§13.3); else its own turn once the round runs (round 0 is the mulligans, §13.2).
  const ownRound =
    view !== null &&
    view.result === null &&
    view.round > 0 &&
    view.own.active === view.own.viewer &&
    view.team.ended[slot] !== true;
  const yourMove = held && view !== null && view.result === null && awaitsYou(view.own, ownRound);
  useEffect(() => {
    const title = (): string => `${t("Your turn")} · ${SITE_NAME}`;
    if (!yourMove) {
      document.title = documentTitleFor(paths.duos(matchId));
      return undefined;
    }
    document.title = title();
    // #6765: the shell rewrites the title on a language switch after this effect ran; it reads this one then.
    return registerTitleOverride(title);
  }, [yourMove, matchId, locale]);

  // R2973000: while the game is live, every way off the board (but a forced one) asks first, naming the
  // teammate playing on and the AI taking the seat after the grace (§13.8). A finished game, or a closed or
  // refused socket, is left at once.
  const atStake =
    view !== null && view.result === null && match.connection !== "closed" && match.connection !== "refused";
  const [leaving, setLeaving] = useLeaveGuard(atStake);
  // R9562000: the phone stays lit while this tab plays the live game, as on a 1v1 board.
  useScreenAwake(atStake && held);

  const refusedWith = match.connection === "refused" ? (match.error ?? "no reason given") : null;
  useEffect(() => {
    if (refusedWith !== null) console.error(`The server refused the co-op socket for match ${matchId}: ${refusedWith}`);
  }, [refusedWith, matchId]);

  // R2990000, R2990004: the watchers' emotes, each relay landing once by its `seq`, as the match route's.
  const sideline = useSideline({ engine: getAudioEngine(), globalMute: useSetting("muteSpectatorEmotes") });
  const watcherEmote = match.spectatorEmote;
  const lastWatcherSeq = useRef(0);
  useEffect(() => {
    if (watcherEmote === null || watcherEmote.seq === lastWatcherSeq.current) return;
    lastWatcherSeq.current = watcherEmote.seq;
    sideline.receive(watcherEmote.watcher, watcherEmote.emote);
  }, [watcherEmote, sideline]);

  const graceMs = useTeammateGraceLeft(clock, view === null ? null : view.seat);

  const chrome: DuosChrome = useMemo(() => {
    // `locale`: words follow a language switch (#711).
    void locale;
    return {
      back: <BackLink to={paths.together} label="Back to Friends" showSettings={false} />,
      status: (
        <>
          {t("Co-op match")} ·{" "}
          <ConnectionLine state={match.connection} full={match.full} onReconnect={match.connect} testids={CONNECTION_TESTIDS} />
          {/* R2881000: the server's `watchers {count}` frame, while anyone is watching. */}
          {match.watchers > 0 ? (
            <>
              {" "}·{" "}
              <span data-testid={duosTestid.watchers} data-count={match.watchers} role="status">
                {watchersWords(match.watchers)}
              </span>
            </>
          ) : null}
          {DEV_ONLY ? (
            <>
              {" "}· {t("match")} <code>{matchId}</code>
            </>
          ) : null}
        </>
      ),
      clock: <RoundClock clock={clock} />,
      teammate: match.teammate === null ? null : { ...match.teammate, graceMs },
      onLeave: () => {
        navigate(paths.together);
      },
      leaveRoute: paths.together,
      onMenu: () => {
        navigate(paths.play);
      },
      onWatchReplay: () => {
        setWatching(true);
      },
      playAgain,
    };
  }, [match.connection, match.full, match.connect, clock, graceMs, match.teammate, match.watchers, matchId, locale, playAgain],
  );

  if (view === null) {
    if (match.connection === "refused") {
      return (
        <ShellPanel testId={duosTestid.connecting}>
          <p className="notice" data-testid={duosTestid.refused} role="alert">
            {t("This co-op match isn't available. It may have ended, or it may not be yours to join.")}
          </p>
          <div className="row">
            <a className="button-primary" href={paths.together} onClick={followInApp(paths.together)}>
              {t("Back to Friends")}
            </a>
          </div>
        </ShellPanel>
      );
    }
    // #1599: a socket closed for good before any view (VOIDED_CLOSE_CODE, game/net.ts) has nothing to wait for.
    if (match.connection === "closed") {
      return (
        <ShellPanel testId={duosTestid.connecting}>
          <p className="notice" data-testid={duosTestid.gone} role="alert">
            {t("This co-op match is no longer available. It closed before the board could load.")}
          </p>
          <div className="row">
            <a className="button-primary" href={paths.together} onClick={followInApp(paths.together)}>
              {t("Back to Friends")}
            </a>
          </div>
        </ShellPanel>
      );
    }
    // R3767000: another tab or device took the seat before the first view; a press takes it back.
    if (match.connection === "elsewhere") {
      return (
        <ShellPanel testId={duosTestid.connecting}>
          <p className="notice" data-testid={duosTestid.elsewhere} role="alert">
            {t("This game is open in another tab or on another device.")}
          </p>
          <div className="row">
            <button type="button" className="button-primary" data-testid={duosTestid.playHere} onClick={match.connect}>
              {t("Play here")}
            </button>
          </div>
        </ShellPanel>
      );
    }
    return (
      <Loading what="Joining the co-op match…" slow skeleton="panel" testId={duosTestid.connecting}>
        <p className="auth-hint">
          <ConnectionLine state={match.connection} full={match.full} onReconnect={match.connect} testids={CONNECTION_TESTIDS} />
        </p>
      </Loading>
    );
  }

  if (watching && view.result !== null) {
    return (
      <CatalogContext.Provider value={lookup}>
        {/* R4619000: Back means the replay's corner arrow; first, so what the replay opens is a layer above it. */}
        <BackLayer
          onClose={() => {
            setWatching(false);
          }}
        />
        <DuosReplay
          matchId={matchId}
          onLeave={() => {
            setWatching(false);
          }}
        />
      </CatalogContext.Provider>
    );
  }

  return (
    <div className="app-shell app-shell--wide">
      {held ? <RoundAlarm clock={clock} waiting={yourMove} running={ownRound} /> : null}
      <CatalogContext.Provider value={lookup}>
        <DuosChromeContext.Provider value={chrome}>
          <DuosBoard
            view={view}
            legal={match.legal}
            onAction={match.send}
            pings={match.pings}
            onPing={match.sendPing}
            jloreCapped={match.jloreCapped}
            economy={match.economy}
            forecast={match.forecast}
            sideline={sideline}
            stingKey={stingKey}
            error={
              refusedWith === null
                ? match.error
                : t("{reason}. Head back to Friends.", { reason: connectionWords("refused") })
            }
          />
        </DuosChromeContext.Provider>
        {leaving === null ? null : (
          <ConfirmLeaveMatch
            body={t(
              "Your teammate plays on without you. After {seconds} seconds the AI plays your seat until you come back.",
              { seconds: formatNumber(DISCONNECT_GRACE_SECONDS) },
            )}
            onStay={() => {
              setLeaving(null);
            }}
            onLeave={leaving.leave}
          />
        )}
      </CatalogContext.Provider>
    </div>
  );
}

export default DuosRoute;
