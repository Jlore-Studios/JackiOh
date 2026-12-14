// `/daily/:matchId` (#3727): one daily game's board, the ordinary `game/Game.tsx` fed from the server's read
// (`GET /api/daily/games/:matchId`: the seat's `view` and `legal`). No socket and no engine runs here: each
// action is one `POST …/actions` sent `after` the last action the board read, under a fresh nonce (the same
// nonce sent again applies once), and the board draws the answer. A read already out when the player acts
// may land after the action's answer; the board drops any answer below the shown game's `seq`, so it never
// goes backwards (#4846). A refusal reads the game again: `stale`
// means it moved on meanwhile (the opponent, or this game in another tab), and `time_up`, `not_your_move`
// or `illegal` say so in the server's words over the game as it now stands.
//
// Only the player holding the move sends anything but a concede (§9.13: the server answers anything else
// `not_your_move`). "End turn automatically" (R345), which `Game.tsx` sends once whenever the setting and the
// view differ, whoever's turn it is, is held until the move is the player's and sent then if it still differs.
// It is held through the mulligan too, where both seats hold the move (R3727002): sent on the board's own, it would
// add a row to the game's log under the other seat's keep, which would answer `stale`. It goes out just before the
// player's own keep or mulligan instead, so it is in the game before the mulligan's last answer starts a turn (#3841).
//
// The clock pill (`DailyClockPill.tsx`) says who holds the move and how long it has left. Once the move has
// passed on and another game waits on the player (`nextGame`), Next game opens it. The board reads again
// when the social read says the games waiting on the player changed (the opponent moved, or the count
// dropped while the move is the player's, which ends the game: R6544000), and every
// `DAILY_REREAD_MS` while the tab shows and when it shows again, which shows an end the count does not
// (R3840000). Once the game is over, Rematch sends its opponent a new daily challenge at the same mode and time per move (§9.13).
// An opponent whose account was deleted after the game reads "a deleted account" and gets no Rematch (R4621000).
// A KY's Competition question shows no 60-second countdown here (R3727003): the move's deadline is its window.
//
// The board shows what every table shows (R3855000): its hero names the opponent, its rail lists the modifiers
// in play (R169), the seat's forecast of its attacks rides the read and draws an aimed attack's outcomes
// (R3477000), and a finished game's Watch the replay opens the server's replay of it.
//
// A finished game whose moves the retention purge took reads `expired` (R3934000): no view, so no board, only its
// result with both heroes' life, when it ended, a line saying its moves are no longer kept and Back to daily
// games. It offers no replay (the log is gone) and no Rematch, and it is read no more.
//
// A finished game that is not voided tells the page it paid (R5231000): `announceWallet()` and `reloadOwnProficiency()`,
// once, as the match screen does (R4977000).
//
// While the move is the player's the tab reads "Your move · JackiOh" (#6480), and goes back to the page's own
// title once the move has passed on or the game is over.
//
// CLAUDE.md rule 7: who holds the move, its deadline, what is legal and every refusal are the server's.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactElement } from "react";

import type { ActionBody } from "@jackioh/shared";

import { reloadOwnProficiency } from "../cards/proficiencySync.ts";
import { announceWallet } from "../economy/wallet.ts";
import { FormatBadge } from "../game/FormatPicker.tsx";
import Game from "../game/Game.tsx";
import { CatalogContext } from "../game/catalog.ts";
import { MainMenuButton } from "../game/MainMenuButton.tsx";
import { ModifierList } from "../game/ModifierList.tsx";
import { pollWhileVisible } from "../game/net.ts";
import { outcomeFor } from "../game/Result.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { formatDateTime, formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Loading, SITE_NAME, ShellPanel, documentTitleFor } from "../main.tsx";
import { ApiRequestError } from "../net/api.ts";
import { BackLayer } from "../net/backLayers.ts";
import { getDailyGame, sendDailyAction, type DailyExpiredGame, type DailyGame } from "../net/daily.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { withSession } from "../net/gate.ts";
import { registerTitleOverride } from "../net/head.ts";
import { navigate, paths } from "../net/navigate.ts";
import OpenedReplay from "../replay/OpenedReplay.tsx";
import { openOnlineMatchReplay } from "../replay/sources.ts";
import { BackLink } from "../routes/nav.tsx";
import { playerName } from "../routes/replayWords.ts";
import { useCatalogLookup } from "../together/catalog.ts";
import { useSocialReads } from "../together/socialPoll.ts";
import { DailyClockPill, resultLine } from "./DailyClockPill.tsx";
import { DAILY_REREAD_MS, DAILY_TICK_MS } from "./config.ts";
import { NewDailyDialog } from "./NewDailyDialog.tsx";
import { dailyTestid } from "./testids.ts";

import "./daily.css";

/** The words a finished game's result says when the move's time ran out (R3727000), else none. */
export function onTimeWords(game: DailyGame): string | undefined {
  const { result, viewer } = game.view;
  if (!game.lostOnTime || result === null) return undefined;
  return outcomeFor(result, viewer) === "win" ? t("Won on time") : t("Lost on time");
}

type AutoEndTurn = Extract<ActionBody, { type: "setAutoEndTurn" }>;

/** A fresh nonce per action: the server applies an action sent twice under one nonce once. */
function nonce(): string {
  return crypto.randomUUID();
}

/** R3934000: a finished game whose moves are no longer kept, as its result: the list's row, from the stored board. */
function ExpiredGame({ game }: { game: DailyExpiredGame }): ReactElement {
  return (
    <ShellPanel testId={dailyTestid.expired}>
      <h2 data-testid={dailyTestid.expiredResult} data-outcome={game.result?.outcome ?? "none"}>
        {resultLine(game)}
      </h2>
      <p>
        {t("vs {opponent}", { opponent: playerName(game.opponent.username) })} · {t("Turn {n}", { n: formatNumber(game.turn) })}
      </p>
      <p>{t("You {me} – {them} Opponent", { me: formatNumber(game.life.me), them: formatNumber(game.life.them) })}</p>
      {game.endedAt === null ? null : <p>{t("Ended {when}", { when: formatDateTime(game.endedAt) })}</p>}
      <p className="notice" role="note">
        {t("This game's moves are no longer kept, so it can't be shown or replayed.")}
      </p>
      <div className="row">
        <button type="button" className="button-primary" data-testid={dailyTestid.backToList} data-route={paths.daily} onClick={() => navigate(paths.daily)}>
          {t("Back to daily games")}
        </button>
        {/* #4742, R4742000: an expired game's result is an end of game too. */}
        <MainMenuButton
          testid={dailyTestid.mainMenu}
          onClick={() => {
            navigate(paths.play);
          }}
        />
      </div>
    </ShellPanel>
  );
}

export default function DailyBoard({ matchId }: { matchId: string }): ReactElement {
  const locale = useLocale();
  const lookup = useCatalogLookup();
  const now = useVisibleNow(DAILY_TICK_MS);
  const [game, setGame] = useState<DailyGame | null>(null);
  const [expired, setExpired] = useState<DailyExpiredGame | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reads, setReads] = useState(0);
  const [rematching, setRematching] = useState(false);
  const [watching, setWatching] = useState(false);
  const current = useRef<DailyGame | null>(null);
  useLayoutEffect(() => {
    current.current = game;
  }, [game]);
  const sending = useRef(false);
  const [sends, setSends] = useState(0);
  const heldAutoEndTurn = useRef<AutoEndTurn | null>(null);
  const { dailyWaiting } = useSocialReads();

  const reread = useCallback((): void => {
    setReads((before) => before + 1);
  }, []);

  useEffect(() => {
    let canceled = false;
    attempt(() => getDailyGame(matchId)).then(
      (answer) => {
        if (canceled) return;
        // Every live answer carries the log row it was read at (`DailyGame.seq`, which the next action is
        // sent `after`), so a live answer below the shown game's `seq` is a read that was already out when
        // a newer answer landed, and is dropped (#4846); an equal one still applies, so a reread refreshes
        // the clock. An `expired` answer carries no `seq` and always applies: the purge only moves forward,
        // so it is newer than any live board of this game. A live answer can never land after one did —
        // same-path reads join while one is out (R3206000), and once the game is gone the poll, the social
        // read and `send` all stop reading — so the live branch needs no expired check.
        // R3934000: the board is gone with the moves, so the slow poll, which reads a game not over, has none to read.
        if ("expired" in answer) {
          setExpired(answer);
          setGame(null);
        } else {
          const shown = current.current;
          if (shown !== null && shown.matchId === answer.matchId && answer.seq < shown.seq) return;
          setGame(answer);
          setExpired(null);
        }
        setLoadError(null);
      },
      (cause: unknown) => {
        if (!canceled) setLoadError(messageOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
  }, [matchId, reads]);

  // #6480: the tab says when the move is the player's, as the match and co-op boards say Your turn (#1792), so a
  // game left open in a background tab can be found. Any other state, an expired game or a failed read included,
  // keeps the page's own title. The bell's hidden-tab count leaves this title alone for that reason (R4039001).
  const yourMove = game !== null && !game.over && game.hasMove;
  useEffect(() => {
    const title = (): string => `${t("Your move")} · ${SITE_NAME}`;
    if (!yourMove) {
      document.title = documentTitleFor(paths.dailyGame(matchId));
      return undefined;
    }
    document.title = title();
    // The shell rewrites the title on a language switch after this effect ran; it reads this one then.
    return registerTitleOverride(title);
  }, [yourMove, matchId, locale]);

  // The games waiting on the player changed: the opponent may have moved here (shown at once while
  // the move is not the player's), or the game may have ended while the move is the player's, which lowers
  // the count the server's read carries (R6544000). A rise while the move is the player's cannot be this
  // game, so only a drop reads it again — and never while one of the board's own actions is in flight,
  // which answers with the game as it stands.
  const waitingSeen = useRef(dailyWaiting);
  useEffect(() => {
    if (waitingSeen.current === dailyWaiting) return;
    const fell = dailyWaiting < waitingSeen.current;
    waitingSeen.current = dailyWaiting;
    const shown = current.current;
    if (shown === null) return;
    if (!shown.hasMove) reread();
    else if (fell && !sending.current) reread();
  }, [dailyWaiting, reread]);

  // R3840000: a game can end on the opponent's move, or while the move is the player's, with the count of games waiting on the player unchanged,
  // so the board also reads on a slow period and when the tab shows again (R3205000: a hidden tab reads nothing). Nothing changes once over.
  useEffect(
    () =>
      pollWhileVisible(() => {
        const shown = current.current;
        if (shown !== null && !shown.over && !sending.current) reread();
      }, DAILY_REREAD_MS),
    [reread],
  );

  const send = useCallback(
    (action: ActionBody): void => {
      const shown = current.current;
      if (action.type === "setAutoEndTurn" && (shown === null || !shown.hasMove || shown.view.phase === "mulligan" || sending.current)) {
        heldAutoEndTurn.current = action;
        return;
      }
      // One action at a time: the next is sent after the answer, which names the seq it follows.
      if (shown === null || sending.current) return;
      // #3841: the held setting goes just before the player's own mulligan answer, so it is in the game before the
      // mulligan's last answer can start a turn that ends itself, and adds no window the answer does not open.
      const held = action.type === "mulligan" && shown.view.phase === "mulligan" ? heldAutoEndTurn.current : null;
      const setting = held !== null && (shown.view.autoEndTurn !== false) !== held.enabled ? held : null;
      if (held !== null) heldAutoEndTurn.current = null;
      sending.current = true;
      setError(null);
      let after = shown.seq;
      let settingSent = setting === null;
      attempt(async () => {
        if (setting !== null) {
          const answer = await sendDailyAction(matchId, { after, nonce: nonce(), action: setting });
          setGame(answer);
          after = answer.seq;
          settingSent = true;
        }
        return sendDailyAction(matchId, { after, nonce: nonce(), action });
      })
        .then(
          (answer) => {
            setGame(answer);
          },
          (cause: unknown) => {
            // The setting did not land, so the next answer's board sends it again; the mulligan was never sent.
            if (!settingSent) heldAutoEndTurn.current = setting;
            // Behind: the game moved on meanwhile, so the board reads it and says nothing.
            if (!(cause instanceof ApiRequestError && cause.status === 409 && cause.code === "stale")) setError(messageOf(cause));
            if (cause instanceof ApiRequestError) reread();
          },
        )
        .finally(() => {
          sending.current = false;
          setSends((before) => before + 1);
        });
    },
    [matchId, reread],
  );

  // The held "End turn automatically", once the move is the player's and nothing is in flight.
  useEffect(() => {
    const held = heldAutoEndTurn.current;
    if (held === null || game === null || game.over || !game.hasMove || game.view.phase === "mulligan" || sending.current) return;
    heldAutoEndTurn.current = null;
    if ((game.view.autoEndTurn !== false) !== held.enabled) send(held);
  }, [game, sends, send]);

  // R5231000: a finished game that is not voided has paid this account (§9.13, the same write as a live game's, R4977000):
  // the pill reads the wallet again and the page loads its card proficiency again, once per board
  // however many reads, rerenders or resends follow. An expired board (R3934000) has no `game` and announces nothing.
  const paid = game !== null && game.over && game.view.result?.reason !== "voided";
  const announced = useRef(false);
  useEffect(() => {
    if (!paid || announced.current) return;
    announced.current = true;
    announceWallet();
    reloadOwnProficiency();
  }, [paid]);

  if (expired !== null) return <ExpiredGame game={expired} />;

  if (game === null) {
    if (loadError !== null) {
      return (
        <ShellPanel testId={dailyTestid.board}>
          <p className="notice" data-testid={dailyTestid.boardError} role="alert">
            {t("This daily game didn't load: {message}", { message: t(loadError) })}
          </p>
          <div className="row">
            <button type="button" className="button-primary" data-testid={dailyTestid.boardRetry} onClick={reread}>
              {t("Try again")}
            </button>
            <button type="button" data-testid={dailyTestid.backToList} data-route={paths.daily} onClick={() => navigate(paths.daily)}>
              {t("Back to daily games")}
            </button>
          </div>
        </ShellPanel>
      );
    }
    return <Loading what="Loading your game…" slow skeleton="panel" />;
  }

  const opponent = playerName(game.opponent.username);
  // R4621000: an account deleted after the game ended has no account to challenge.
  const opponentGone = game.opponent.username === "";

  if (watching && game.view.result !== null) {
    return (
      <CatalogContext.Provider value={lookup}>
        {/* R4619000: Back means the replay's corner arrow; first, so what the replay opens is a layer above it. */}
        <BackLayer
          onClose={() => {
            setWatching(false);
          }}
        />
        <OpenedReplay
          load={() => withSession((token) => openOnlineMatchReplay(token, game.matchId))}
          opponentLabel={opponent}
          onLeave={() => {
            setWatching(false);
          }}
        />
      </CatalogContext.Provider>
    );
  }

  const next = game.nextGame;
  const nextButton =
    !game.hasMove && next !== null ? (
      <button
        type="button"
        className="button-primary"
        data-testid={dailyTestid.nextGame}
        data-route={paths.dailyGame(next)}
        onClick={() => {
          navigate(paths.dailyGame(next));
        }}
      >
        {t("Next game")}
      </button>
    ) : null;

  return (
    <div
      className="app-shell app-shell--wide daily-board"
      data-testid={dailyTestid.board}
      data-match-id={game.matchId}
      data-has-move={game.hasMove ? "true" : "false"}
    >
      <CatalogContext.Provider value={lookup}>
        <Game
          view={game.view}
          legal={game.legal}
          forecast={game.forecast}
          enemyLabel={opponent}
          onAction={send}
          error={error}
          wearCosmetics
          trackStats
          endTurnLabel={t("End turn and send")}
          sequenceClock={false}
          resultReason={onTimeWords(game)}
          turnClock={game.over ? undefined : <DailyClockPill holds={game.holds} seat={game.seat} now={now} />}
          phoneRailTop
          boardRail={
            <>
              <BackLink to={paths.daily} label="Back to daily games" showSettings={false} />
              {/* R169: every live modifier in full, one tap away, as every other table's rail lists them. */}
              <ModifierList view={game.view} opponentLabel={t("Opponent")} />
              {/* R6371000: the format the game was dealt in, as an online board's rail names it. */}
              {game.format === undefined ? null : (
                <p className="match-format">
                  <FormatBadge format={game.format} testid={dailyTestid.boardFormat} />
                </p>
              )}
              {game.olderCatalog ? (
                <p className="daily-board-notice" data-testid={dailyTestid.olderCatalog} role="note">
                  {t("This game plays on the card version it started on, an older one than today's.")}
                </p>
              ) : null}
              {game.over ? null : nextButton}
            </>
          }
          resultActions={
            <>
              {nextButton}
              {opponentGone ? null : (
                <button
                  type="button"
                  data-testid={dailyTestid.rematch}
                  onClick={() => {
                    setRematching(true);
                  }}
                >
                  {t("Rematch")}
                </button>
              )}
              {game.view.result?.reason === "voided" ? null : (
                <button
                  type="button"
                  data-testid={dailyTestid.watchReplay}
                  onClick={() => {
                    setWatching(true);
                  }}
                >
                  {t("Watch the replay")}
                </button>
              )}
              <button type="button" data-testid={dailyTestid.backToList} data-route={paths.daily} onClick={() => navigate(paths.daily)}>
                {t("Back to daily games")}
              </button>
              {/* #4742, R4742000: beside Back to daily games, out to the Play menu. */}
              <MainMenuButton
                testid={dailyTestid.mainMenu}
                onClick={() => {
                  navigate(paths.play);
                }}
              />
            </>
          }
        />
      </CatalogContext.Provider>
      {rematching ? (
        <NewDailyDialog
          rematch={{ opponent: game.opponent, mode: game.mode, perMoveDays: game.perMoveDays, ...(game.format === undefined ? {} : { format: game.format }) }}
          onClose={() => {
            setRematching(false);
          }}
          onDone={() => {
            setRematching(false);
            navigate(paths.daily);
          }}
        />
      ) : null}
    </div>
  );
}
