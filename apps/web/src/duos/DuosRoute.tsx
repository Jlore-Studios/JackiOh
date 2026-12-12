// `/duos/<matchId>` (#936 S8, B61–B64): the networked co-op board over `/ws/duos`.
//
// As `/match/<id>` is (routes/match.tsx), the route is intent in and views out: it renders the
// `DuosView` and `legal` the server pushed (`socket.ts`) through `DuosBoard` and sends what the board
// reports straight back. CLAUDE.md rule 7: nothing on screen comes from anywhere but the view.
//
// The catalog is the one the client ships (together/catalog.ts), so cards wear their names from the
// first render; the provider is always rendered, so the board never remounts. "Watch the replay"
// (#965, §13.9) swaps the board for `DuosReplay.tsx`. The route hands each renewal of the gate's
// bearer to the socket (R194, R1115000); the gate keys the route by the provider session, so a new
// session opens a new socket.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactElement } from "react";

import type { ActionBody } from "@jackioh/shared";
import { DISCONNECT_GRACE_SECONDS, SERIES_POLL_SECONDS } from "@jackioh/server-config";

import { BoardScopeContext } from "../audio/boardScope.ts";
import { getAudioEngine, useTurnClockAlarm } from "../audio/index.ts";
import type { AudioScope } from "../audio/types.ts";
import { CatalogContext } from "../game/catalog.ts";
import { useFrameFor, useReducedMotion } from "../game/Clock.tsx";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { urgencyLevelFor } from "../game/clockUrgency.ts";
import ConfirmLeaveMatch from "../game/ConfirmLeaveMatch.tsx";
import { connectionWords } from "../game/connectionWords.ts";
import { awaitsYou, installDevHandle, pollWhileVisible, remainingMs, viewDerivedState } from "../game/net.ts";
import { readPlayLean } from "../game/playLean.ts";
import { useRopeBuzz } from "../haptics/ropeBuzz.ts";
import { formatNumber, formatSeconds, t, useLocale } from "../i18n/i18n.ts";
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
import { DUOS_CLOCK_TICK_MS } from "./config.ts";
import { DuosChromeContext, type DuosChrome, type DuosPlayAgain } from "./context.ts";
import { DuosBoard } from "./DuosBoard.tsx";
import DuosReplay from "./DuosReplay.tsx";
import { duelOf, teammateOf } from "./seats.ts";
import { useDuosMatch, type DuosClockReading, type DuosConnection } from "./socket.ts";
import { duosTestid } from "./testids.ts";
import { messageOf } from "../net/errors.ts";

const DEV_ONLY = import.meta.env.MODE !== "production";

/** The connection line: the words for a player, the raw state for tests, a retry while reconnecting and Play here (R3767000) once another tab or device took the seat. */
function ConnectionLine({ state, onReconnect }: { state: DuosConnection; onReconnect: () => void }): ReactElement {
  return (
    <>
      <span data-testid={duosTestid.connection} data-connection={state}>
        {connectionWords(state)}
      </span>
      {state === "reconnecting" ? (
        <>
          {" "}
          <button type="button" className="link-button" data-testid={duosTestid.reconnect} onClick={onReconnect}>
            {t("Reconnect now")}
          </button>
        </>
      ) : null}
      {state === "elsewhere" ? (
        <>
          {" "}
          <button type="button" className="link-button" data-testid={duosTestid.playHere} onClick={onReconnect}>
            {t("Play here")}
          </button>
        </>
      ) : null}
    </>
  );
}

/** The milliseconds left on the round clock's deadline, re-read every DUOS_CLOCK_TICK_MS; null without one. */
function useRoundLeft(clock: DuosClockReading | null): number | null {
  const [, setTick] = useState(0);
  const deadline = clock?.roundDeadline ?? null;
  useEffect(() => {
    if (deadline === null) return undefined;
    const timer = window.setInterval(() => {
      setTick((count) => count + 1);
    }, DUOS_CLOCK_TICK_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [deadline]);
  return clock === null ? null : remainingMs(deadline, clock);
}

/**
 * R6428000: the milliseconds left on the teammate's disconnect grace, re-read every DUOS_CLOCK_TICK_MS; null
 * without one. Only the teammate's own seat key is read (§13.8): the frame's other seats' graces draw nothing.
 */
function useTeammateGraceLeft(clock: DuosClockReading | null, seat: DuosSeat | null): number | null {
  const [, setTick] = useState(0);
  const deadline = clock === null || seat === null ? null : clock.graceDeadlines[teammateOf(seat)];
  useEffect(() => {
    if (deadline === null) return undefined;
    const timer = window.setInterval(() => {
      setTick((count) => count + 1);
    }, DUOS_CLOCK_TICK_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [deadline]);
  return clock === null ? null : remainingMs(deadline, clock);
}

/**
 * B38: the round clock, beside End turn, while a round is running on one. R6224000: it reads R439's last 30
 * seconds (`data-urgency`) on every seat that sees it, as the 1v1 turn clock's line does.
 */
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
        {formatSeconds(seconds)}
      </span>
    </span>
  );
}

/** R5633000: the alarm's own scope; it closes when the board leaves, cutting booked beats. */
function useAlarmScope(): AudioScope {
  const scopeRef = useRef<AudioScope | null>(null);
  const scope = (scopeRef.current ??= getAudioEngine().scope());
  useEffect(() => {
    if (scopeRef.current === null) scopeRef.current = getAudioEngine().scope();
    return () => {
      scopeRef.current?.close();
      scopeRef.current = null;
    };
  }, []);
  return scope;
}

/** R6224000: the round clock's beats and buzz, fed by the remaining time and gated as `RoundAlarm` says. */
function RoundBeats({ left, waiting, running }: { left: number | null; waiting: boolean; running: boolean }): null {
  // The page repaints at most once a second while hidden (R506); under jsdom `document` is undefined or visible.
  const hidden = typeof document === "undefined" ? false : document.visibilityState === "hidden";
  useTurnClockAlarm(left, waiting, hidden);
  useRopeBuzz(left, running);
  return null;
}

/**
 * R6224000: the co-op round clock's alarm (R439, R506, R4562000, R268) and buzz (R6125000). It sits above the
 * board, not inside `RoundClock`, because `DuosBoard`'s portal hands the clock to whichever duel is showing and
 * a flip remounts that `Game`; the alarm's memory here survives the flip, so no second falls twice. It owns
 * its audio scope, closed when the board leaves (R5633000). `waiting`: the game waits on the viewer's seat
 * (a mulligan owed, its running turn, a prompt held); `running`: that seat's own running round alone.
 * Renders nothing.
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
  const left = useRoundLeft(clock);
  const scope = useAlarmScope();
  return (
    <BoardScopeContext.Provider value={scope}>
      <RoundBeats left={left} waiting={waiting} running={running} />
    </BoardScopeContext.Provider>
  );
}

/** R2092000: both offers made a match; the board goes there. */
function goToMatch(matchId: string): void {
  navigate(paths.duos(matchId), { force: true });
}

/**
 * R2092000: this seat's Play again offer and the two seats' status, read every SERIES_POLL_SECONDS
 * while the result is up, and on while this seat's replay of it is open (#6331), as Rematch.tsx
 * reads the rematch's. The state lives above the panel, so the #1755 fold keeps it; a new path
 * remounts the route (`<Gated key={path}>`).
 */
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
  // #965: the result panel's replay is open. Held above the early returns, which a hook may not follow.
  const [watching, setWatching] = useState(false);
  // R6234000: one result-sting key per match id, held on the route, which stays mounted across the
  // replay swap, so the board's remount on Back does not sound the sting twice. A new match id (Play
  // again) gets its own. Apart from the music key: R4606000's music still restarts on Back.
  const stingKey = useMemo(() => ({ matchId }), [matchId]);
  const playAgain = usePlayAgain(matchId, match.view !== null && match.view.result !== null);

  // BUILD M5-T3's `window.__jackioh` outside production: the own duel's view-derived state, which the
  // shared Cypress commands read (`cy.keepMulligans` waits on it), and a duel move's dispatch.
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
          // `playerId` is dropped: the server stamps the authenticated seat.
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
  const clock = useFrameFor(match.clock, view === null || view.result !== null ? null : String(view.round));
  // #1792: the tab says when the game waits on the seat, so a match in a background tab is found: a
  // prompt it holds, its mulligan's included, even once it has ended its turn (§13.3); otherwise its
  // own turn, once the round is running (round 0 is the mulligans, §13.2) and until it ends it.
  const ownRound =
    view !== null &&
    view.result === null &&
    view.round > 0 &&
    view.own.active === view.own.viewer &&
    view.team.ended[slot] !== true;
  const yourMove = view !== null && view.result === null && awaitsYou(view.own, ownRound);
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

  // R2973000: while the co-op game is live, every way off the board (its Back, the browser's Back, any
  // in-app move but a forced one) asks first and names the teammate playing on and the AI taking the
  // seat after the disconnect grace (§13.8). A finished game, or a closed or refused socket, has
  // nothing to come back to, so it is left at once.
  const atStake =
    view !== null && view.result === null && match.connection !== "closed" && match.connection !== "refused";
  const [leaving, setLeaving] = useLeaveGuard(atStake);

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
    // `locale`: the words are drawn in the reader's language, and follow a switch (#711).
    void locale;
    return {
      back: <BackLink to={paths.together} label="Back to Play together" showSettings={false} />,
      status: (
        <>
          {t("Co-op match")} ·{" "}
          <ConnectionLine state={match.connection} onReconnect={match.connect} />
          {/* R2881000: the server's `watchers {count}` frame, while anyone is watching. */}
          {match.watchers > 0 ? (
            <>
              {" "}·{" "}
              <span data-testid={duosTestid.watchers} data-count={match.watchers} role="status">
                {match.watchers === 1 ? t("A friend is watching") : t("{count} friends are watching", { count: match.watchers })}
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
  }, [match.connection, match.connect, clock, graceMs, match.teammate, match.watchers, matchId, locale, playAgain],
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
              {t("Back to Play together")}
            </a>
          </div>
        </ShellPanel>
      );
    }
    // #1599: a socket closed for good before any view (a voided match's VOIDED_CLOSE_CODE, game/net.ts)
    // has nothing left to wait for, so the panel says so rather than Joining.
    if (match.connection === "closed") {
      return (
        <ShellPanel testId={duosTestid.connecting}>
          <p className="notice" data-testid={duosTestid.gone} role="alert">
            {t("This co-op match is no longer available. It closed before the board could load.")}
          </p>
          <div className="row">
            <a className="button-primary" href={paths.together} onClick={followInApp(paths.together)}>
              {t("Back to Play together")}
            </a>
          </div>
        </ShellPanel>
      );
    }
    // R3767000: another tab or device took the seat before the first view; nothing is loading, and a press
    // takes the seat back.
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
      <Loading what="Joining the co-op match…" slow testId={duosTestid.connecting}>
        <p className="auth-hint">
          <ConnectionLine state={match.connection} onReconnect={match.connect} />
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
      <RoundAlarm clock={clock} waiting={yourMove} running={ownRound} />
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
                : t("{reason}. Head back to Play together.", { reason: connectionWords("refused") })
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
