// `/daily/:matchId` (#3727): one daily game's board, `game/Game.tsx` fed from the server's read. No socket and
// no engine: each action is one `POST …/actions` sent `after` the last action read, under a fresh nonce. A read
// already out may land after the action's answer; any answer below the shown `seq` is dropped (#4846). An action
// taken while one is out waits its turn and goes after the answer while the answer still lists it (R8852001). A
// refusal reads the game again: `stale` silently, `time_up`, `not_your_move` or `illegal` in the server's words.
//
// Only the player holding the move sends anything but a concede (§9.13). "End turn automatically" (R345) is held
// until the move is the player's, and through the mulligan (R3727002), where a row under the other seat's keep
// would answer `stale`: it goes out just before the player's own keep or mulligan instead (#3841).
//
// The board reads again when the games waiting on the player change (the opponent moved, or the count dropped on
// the player's move, which ends the game: R6544000), every `DAILY_REREAD_MS` while the tab shows and when it shows
// again (R3840000). Rematch: same mode and time per move (§9.13); none against a deleted account
// (R4621000). A KY's Competition question shows no 60-second countdown here (R3727003). The board and its
// replay draw the cards of the catalog version the game is pinned to (R8750001).
//
// As every table (R3855000): the opponent's name, the modifiers (R169), the forecast (R3477000), Watch the replay.
// A purged game reads `expired` (R3934000): only its result, no replay or Rematch, and it is read no more.
// A finished game that is not voided tells the page it paid (R5231000), once, as the match screen does (R4977000).
// R9238000: a game opened on the opponent's new moves plays them first, and Replay last turn shows their last turn again
// (`opponentTurn.ts`); while one plays, the board is a replay's and sends nothing: what waited to go goes after it.
// "Your move · JackiOh" titles the tab while the move is the player's (#6480).
// R9144000: a read or action answered takes this game's notices from the tab's toast; a push about this game reads
// again, and only an answer to a request sent after it takes them.
//
// Rule 7: who holds the move, its deadline, what is legal and every refusal are the server's.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactElement } from "react";

import type { ActionBody } from "@jackioh/shared";

import { reloadOwnProficiency } from "../cards/proficiencySync.ts";
import { announceWallet } from "../economy/wallet.ts";
import { FormatBadge } from "../game/FormatPicker.tsx";
import Game from "../game/Game.tsx";
import { CatalogContext } from "../game/catalog.ts";
import { sameData } from "../game/Card.tsx";
import { catalogLookupAt } from "../game/currentCatalog.ts";
import { MainMenuButton } from "../game/MainMenuButton.tsx";
import { ModifierList } from "../game/ModifierList.tsx";
import { pollWhileVisible } from "../game/net.ts";
import { outcomeFor } from "../game/Result.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatDateTime, formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { DAILY_BOARD_KINDS, isAboutDailyGame } from "../inbox/feed.ts";
import { Loading, SITE_NAME, ShellPanel, documentTitleFor } from "../main.tsx";
import { ApiRequestError } from "../net/api.ts";
import { BackLayer } from "../net/backLayers.ts";
import { getDailyGame, sendDailyAction, type DailyExpiredGame, type DailyGame } from "../net/daily.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { readFailureOf, withSession, type ReadFailure } from "../net/gate.ts";
import { registerTitleOverride } from "../net/head.ts";
import { navigate, paths } from "../net/navigate.ts";
import OpenedReplay from "../replay/OpenedReplay.tsx";
import { openOnlineMatchReplay } from "../replay/sources.ts";
import { BackLink } from "../routes/nav.tsx";
import { playerName } from "../routes/replayWords.ts";
import { notificationAnswered, onNotificationPush, useSocialReads } from "../together/socialPoll.ts";
import { DailyClockPill, resultLine } from "./DailyClockPill.tsx";
import { DAILY_REREAD_MS, DAILY_TICK_MS } from "./config.ts";
import { dropFirstRead, firstRead } from "./firstRead.ts";
import { NewDailyDialog } from "./NewDailyDialog.tsx";
import { useOpponentTurn } from "./opponentTurn.ts";
import { dailyTestid } from "./testids.ts";

import "./daily.css";

/** The words a finished game's result says when the move's time ran out (R3727000), else none. */
export function onTimeWords(game: DailyGame): string | undefined {
  const { result, viewer } = game.view;
  if (!game.lostOnTime || result === null) return undefined;
  return outcomeFor(result, viewer) === "win" ? t("Won on time") : t("Lost on time");
}

const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;

type AutoEndTurn = Extract<ActionBody, { type: "setAutoEndTurn" }>;

/** The server applies an action sent twice under one nonce once. */
function nonce(): string {
  return crypto.randomUUID();
}

/** R3934000: a finished game whose moves are no longer kept, as its result. */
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
      {game.endedAt === null ? null : <p>{t("Ended {when}", { when: formatDateTime(game.endedAt, { dateStyle: "medium", timeStyle: "short" }) })}</p>}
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
  const now = useVisibleNow(DAILY_TICK_MS);
  const [game, setGame] = useState<DailyGame | null>(null);
  const [expired, setExpired] = useState<DailyExpiredGame | null>(null);
  const [loadFailure, setLoadFailure] = useState<ReadFailure | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reads, setReads] = useState(0);
  const [rematching, setRematching] = useState(false);
  const [watching, setWatching] = useState(false);
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const theirTurn = useOpponentTurn(game, root, setError);
  const { opened: openTurn, board: turnBoard, step } = theirTurn;
  const playing = step !== null;
  // R4606000: one game's music, however many boards its playbacks mount.
  const musicKey = useMemo(() => ({ matchId }), [matchId]);
  const current = useRef<DailyGame | null>(null);
  useLayoutEffect(() => {
    current.current = game;
  }, [game]);
  const sending = useRef(false);
  const [sends, setSends] = useState(0);
  const heldAutoEndTurn = useRef<AutoEndTurn | null>(null);
  /** The action now out, and those taken since, in order (R8852001). */
  const out = useRef<ActionBody | null>(null);
  const waiting = useRef<ActionBody[]>([]);
  const { dailyWaiting } = useSocialReads();

  const reread = useCallback((): void => {
    setReads((before) => before + 1);
  }, []);

  /** R9144000: the game this board is mounted on, how many pushes about it came, and whether one owes a read. */
  const onBoard = useRef<string | null>(null);
  const noticed = useRef(0);
  const owesRead = useRef(false);
  useLayoutEffect(() => {
    onBoard.current = matchId;
    return () => {
      onBoard.current = null;
      owesRead.current = false;
    };
  }, [matchId]);

  useEffect(
    () =>
      onNotificationPush((row) => {
        if (!isAboutDailyGame(row, matchId)) return;
        noticed.current += 1;
        // An action out: its answer may predate the move, so read once it has settled.
        if (sending.current) owesRead.current = true;
        else reread();
      }),
    [matchId, reread],
  );

  /** R9144000: a request sent at `noticedThen` pushes was answered, so this game's notices are dealt with. */
  const dealtWith = useCallback((game: string, noticedThen: number): void => {
    if (onBoard.current !== game || noticed.current !== noticedThen) return;
    for (const kind of DAILY_BOARD_KINDS) notificationAnswered(kind, game);
  }, []);

  useEffect(() => {
    let canceled = false;
    const noticedThen = noticed.current;
    attempt(() => (reads === 0 ? firstRead(matchId) : getDailyGame(matchId))).then(
      (answer) => {
        dropFirstRead();
        if (canceled) return;
        // A live answer below the shown `seq` was already out when a newer one landed: dropped (#4846); an
        // equal one applies, refreshing the clock. `expired` always applies (the purge only moves forward), and
        // no live answer lands after it (R3206000 joins same-path reads; nothing reads once the game is gone).
        // R3934000: the slow poll then has no game to read.
        if ("expired" in answer) {
          setExpired(answer);
          setGame(null);
        } else {
          const shown = current.current;
          if (shown !== null && shown.matchId === answer.matchId && answer.seq < shown.seq) return;
          setGame(answer);
          openTurn(answer);
          setExpired(null);
        }
        setLoadFailure(null);
        dealtWith(matchId, noticedThen);
      },
      (cause: unknown) => {
        if (!canceled) setLoadFailure(readFailureOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
  }, [matchId, reads, dealtWith, openTurn]);

  // #6480: the tab says when the move is the player's, as the match and co-op boards say Your turn (#1792), so a
  // game left open in a background tab can be found. The bell's hidden-tab count leaves this title alone for that
  // reason (R4039001).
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

  // The waiting count changed: the opponent may have moved, or the game ended on the player's move, which lowers
  // the count (R6544000). A rise on the player's move cannot be this game, so only a drop reads again, and never
  // while one of the board's own actions is in flight.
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

  // R3840000: an end can leave the waiting count unchanged, so the board also reads on a slow period and when
  // the tab shows again (R3205000: a hidden tab reads nothing).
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
      if (shown === null) return;
      // One action at a time: the next is sent after the answer. The same one twice over is one press too many.
      if (sending.current) {
        if (!sameData(waiting.current.at(-1) ?? out.current, action)) waiting.current.push(action);
        return;
      }
      // #3841: the held setting goes just before the player's own mulligan answer, before a turn can start.
      const held = action.type === "mulligan" && shown.view.phase === "mulligan" ? heldAutoEndTurn.current : null;
      const setting = held !== null && (shown.view.autoEndTurn !== false) !== held.enabled ? held : null;
      if (held !== null) heldAutoEndTurn.current = null;
      sending.current = true;
      out.current = action;
      setError(null);
      const noticedThen = noticed.current;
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
            dealtWith(matchId, noticedThen);
          },
          (cause: unknown) => {
            waiting.current = [];
            // The setting did not land, so the next answer's board sends it again; the mulligan was never sent.
            if (!settingSent) heldAutoEndTurn.current = setting;
            // Behind: the board reads again and says nothing.
            if (!(cause instanceof ApiRequestError && cause.status === 409 && cause.code === "stale")) setError(messageOf(cause));
            if (cause instanceof ApiRequestError) reread();
          },
        )
        .finally(() => {
          sending.current = false;
          setSends((before) => before + 1);
          if (owesRead.current) {
            owesRead.current = false;
            reread();
          }
        });
    },
    [matchId, reread, dealtWith],
  );

  useEffect(() => {
    const held = heldAutoEndTurn.current;
    if (held === null || playing || game === null || game.over || !game.hasMove || game.view.phase === "mulligan" || sending.current) return;
    heldAutoEndTurn.current = null;
    if ((game.view.autoEndTurn !== false) !== held.enabled) send(held);
  }, [game, sends, send, playing]);

  // R8852001: the next action taken while one was out, if the answer still lists it; else none of them.
  useEffect(() => {
    const [next, ...rest] = waiting.current;
    if (next === undefined || playing || game === null || sending.current) return;
    const stands = !game.over && game.legal.some((legal) => sameData(legal, next));
    waiting.current = stands ? rest : [];
    if (stands) send(next);
  }, [game, sends, send, playing]);

  // R5231000: a paid game (§9.13, R4977000) announces once per board, however many reads follow. An expired
  // board (R3934000) has no `game`.
  const paid = game !== null && game.over && game.view.result?.reason !== "voided";
  const announced = useRef(false);
  useEffect(() => {
    if (!paid || announced.current) return;
    announced.current = true;
    announceWallet();
    reloadOwnProficiency();
  }, [paid]);

  // A fresh board drops the control the player pressed: its successor takes the focus.
  const turnButton = useRef<HTMLButtonElement>(null);
  const refocus = useRef(false);
  useLayoutEffect(() => {
    if (refocus.current) turnButton.current?.focus({ preventScroll: true });
    refocus.current = false;
  }, [turnBoard]);

  if (expired !== null) return <ExpiredGame game={expired} />;

  if (game === null) {
    if (loadFailure !== null) {
      return (
        <ShellPanel testId={dailyTestid.board}>
          <LoadFailed
            what={t("This daily game didn't load.")}
            failure={loadFailure}
            testId={dailyTestid.boardError}
            retryTestId={dailyTestid.boardRetry}
            onRetry={reread}
          >
            <button type="button" data-testid={dailyTestid.backToList} data-route={paths.daily} onClick={() => navigate(paths.daily)}>
              {t("Back to daily games")}
            </button>
          </LoadFailed>
        </ShellPanel>
      );
    }
    return <Loading what="Loading your game…" slow skeleton="panel" />;
  }

  if (theirTurn.opening) return <Loading what="Loading your game…" slow skeleton="panel" />;

  // R8750001: the cards read as the version the game is pinned to had them (R3727005), never today's.
  const lookup = catalogLookupAt(game.catalogVersion);
  const opponent = playerName(game.opponent.username);
  // R4621000: a deleted account cannot be challenged.
  const opponentGone = game.opponent.username === "";

  if (watching && game.view.result !== null) {
    return (
      <CatalogContext.Provider value={lookup}>
        {/* R4619000: first, so what the replay opens is a layer above it. */}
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

  const turnControl =
    step === null && !theirTurn.canReplay ? null : (
      <button
        ref={turnButton}
        type="button"
        data-testid={step === null ? dailyTestid.replayTurn : dailyTestid.skipTurn}
        disabled={theirTurn.loading}
        onClick={() => {
          refocus.current = true;
          if (step === null) theirTurn.replay();
          else theirTurn.skip();
        }}
      >
        {step === null ? t("Replay last turn") : t("Skip")}
      </button>
    );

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
      ref={setRoot}
      className="app-shell app-shell--wide daily-board"
      data-testid={dailyTestid.board}
      data-match-id={game.matchId}
      data-has-move={game.hasMove ? "true" : "false"}
    >
      <CatalogContext.Provider value={lookup}>
        <Game
          key={`${game.matchId}:${String(turnBoard)}`}
          view={step?.view ?? game.view}
          legal={step === null ? game.legal : NOTHING_LEGAL}
          replay={step !== null}
          replayPrompt
          musicKey={musicKey}
          turnNote={step === null ? undefined : t("Their last turn")}
          // R7363001
          heading={t("Daily game")}
          forecast={game.forecast}
          enemyLabel={opponent}
          onAction={step === null ? send : IGNORE}
          error={error}
          wearCosmetics
          trackStats={step === null}
          statsGameId={game.matchId}
          endTurnLabel={t("End turn and send")}
          sequenceClock={false}
          resultReason={onTimeWords(game)}
          turnClock={game.over ? undefined : <DailyClockPill holds={game.holds} seat={game.seat} now={now} />}
          phoneRailTop
          boardRail={
            <>
              <BackLink to={paths.daily} label="Back to daily games" showSettings={false} />
              {/* R169: every live modifier, as every other table's rail lists them. */}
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
              {turnControl}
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
              {/* #4742, R4742000: out to the Play menu. */}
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
