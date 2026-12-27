// `/battlegrounds/game/:id` (#9262): the screens of #9261 on the server's game. The socket (`online.ts`) fills the store
// they read; this adds what only a live game has: its connection, the way out, and the end as the server told the
// viewer alone (R9262001). Rule 7: intent in, views out.

import { useCallback, useEffect, useMemo, useState, type ReactElement, type ReactNode } from "react";

import { DISCONNECT_GRACE_SECONDS } from "@jackioh/server-config";

import ConnectionLine, { type ConnectionLineTestids } from "../game/ConnectionLine.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { useScreenAwake } from "../game/screenAwake.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { ApiRequestError } from "../net/api.ts";
import { getBattlegroundsGame, getMyBattlegroundsLobby, type BgOwnGame } from "../net/battlegrounds.ts";
import { attempt } from "../net/errors.ts";
import { navigate, paths, useLeaveGuard } from "../net/navigate.ts";
import { followInApp } from "../routes/nav.tsx";
import { Loading, ShellPanel } from "../shell/Loading.tsx";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { enterRanked } from "./Door.tsx";
import { END_READ_ATTEMPTS, END_RETRY_MS } from "./config.ts";
import { useOnlineGame } from "./online.ts";
import { BattlegroundsContext, WayOutContext } from "./store.ts";
import { bgTestid } from "./testids.ts";

const CONNECTION: ConnectionLineTestids = {
  status: bgTestid.connection,
  reconnect: bgTestid.reconnect,
  playHere: bgTestid.playHere,
};

/** What the end screen needs of the server besides the view. */
type OwnEnd = BgOwnGame & { lobby: string | null };

async function readEnd(gameId: string): Promise<OwnEnd> {
  const game = await getBattlegroundsGame(gameId);
  return { ...game, lobby: game.ranked ? null : await getMyBattlegroundsLobby() };
}

/** An answer no later try changes: the mode was closed over a game still on, or the seat or session is not theirs. */
const isFinal = (cause: unknown): boolean => cause instanceof ApiRequestError && [401, 403, 404].includes(cause.status);

/**
 * Read once the viewer is out, and again once the game is over, which the last view may say before the row does. A
 * read that fails, or comes before the rating, is tried `END_READ_ATTEMPTS` times.
 */
function useOwnEnd(gameId: string, stage: "in" | "out" | "over"): OwnEnd | null {
  const [end, setEnd] = useState<OwnEnd | null>(null);
  useEffect(() => {
    if (stage === "in") return undefined;
    let timer: number | undefined;
    let canceled = false;
    let left = END_READ_ATTEMPTS;
    const again = (): void => {
      if (left > 0) timer = window.setTimeout(read, END_RETRY_MS);
    };
    function read(): void {
      left -= 1;
      attempt(() => readEnd(gameId)).then(
        (answer) => {
          if (canceled) return;
          setEnd(answer);
          if (stage === "over" && !answer.over) again();
        },
        (cause: unknown) => {
          if (!canceled && !isFinal(cause)) again();
        },
      );
    }
    read();
    return () => {
      canceled = true;
      window.clearTimeout(timer);
    };
  }, [gameId, stage]);
  return end;
}

/** The rating and what the game did to it, as the leaderboard rounds them. */
function RatingChange({ end }: { end: OwnEnd | null }): ReactElement | null {
  if (end?.ranked !== true) return null;
  if (end.rating === null) return end.over ? null : <p>{t("Your rating changes once the game is over.")}</p>;
  const { before, after } = end.rating;
  const change = after - before;
  const signed = change > 0 ? `+${formatNumber(change)}` : change < 0 ? `−${formatNumber(-change)}` : formatNumber(0);
  return (
    <p className="bg-rated" data-testid={bgTestid.ratingChange} data-change={change}>
      {t("Rating {rating}", { rating: formatNumber(after) })} <strong data-way={change > 0 ? "up" : change < 0 ? "down" : undefined}>{signed}</strong>
    </p>
  );
}

function Notice({ testid, words, children }: { testid: string; words: string; children: ReactNode }): ReactElement {
  return (
    <ShellPanel testId={testid}>
      <p className="notice" role="alert">
        {words}
      </p>
      <div className="row">{children}</div>
    </ShellPanel>
  );
}

function DoorLink(): ReactElement {
  return (
    <a className="button-primary" href={paths.battlegrounds} onClick={followInApp(paths.battlegrounds)}>
      {t("Back to Battlegrounds")}
    </a>
  );
}

/** No view came: a game that is over tells its place and rating, and any other is not there for this player. */
function Gone({ gameId }: { gameId: string }): ReactElement {
  const [end, setEnd] = useState<BgOwnGame | null>(null);
  useEffect(() => {
    let canceled = false;
    attempt(() => readEnd(gameId)).then(
      (answer) => {
        if (!canceled) setEnd(answer);
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
  }, [gameId]);
  if (end === null || end.place === null) {
    const words = end?.over === true ? t("This game was called off. It doesn't count.") : t("This game isn't available. It may have ended, or you may not have a seat in it.");
    return (
      <Notice testid={bgTestid.gone} words={words}>
        <DoorLink />
      </Notice>
    );
  }
  return (
    <ShellPanel testId={bgTestid.ended}>
      <h2>{t("Place {place} of {count}", { place: formatNumber(end.place), count: formatNumber(end.seats) })}</h2>
      <p className="notice">{t("This game is over.")}</p>
      <RatingChange end={{ ...end, lobby: null }} />
      <div className="row">
        <DoorLink />
      </div>
    </ShellPanel>
  );
}

export type BattlegroundsRouteProps = { gameId: string; token: string };

export default function BattlegroundsRoute({ gameId, token }: BattlegroundsRouteProps): ReactElement {
  useLocale();
  const { connection, full, table, store, connect } = useOnlineGame(gameId, token);
  const view = table?.view ?? null;
  const over = view?.phase === "over";
  const out = view !== null && (over || (view.seats[view.seat]?.place ?? null) !== null);
  const held = connection === "open" || connection === "connecting" || connection === "reconnecting";
  const atStake = view !== null && !out && held;
  const end = useOwnEnd(gameId, over ? "over" : out ? "out" : "in");
  // R9562000
  useScreenAwake(atStake);
  const [leaving, setLeaving] = useLeaveGuard(atStake);
  const wayOut = useMemo(
    () =>
      atStake
        ? () => {
            navigate(paths.battlegrounds);
          }
        : null,
    [atStake],
  );
  const [requeuing, setRequeuing] = useState(false);
  const again = useCallback((): void => {
    if (requeuing) return;
    setRequeuing(true);
    // Refused, they press Find a match on the door, which says why.
    void attempt(enterRanked)
      .catch(() => undefined)
      .finally(() => {
        navigate(paths.battlegrounds);
      });
  }, [requeuing]);

  if (connection === "elsewhere" && !out) {
    return (
      <Notice testid={bgTestid.elsewhere} words={t("This game is open in another tab or on another device.")}>
        <button type="button" className="button-primary" data-testid={bgTestid.playHere} onClick={connect}>
          {t("Play here")}
        </button>
      </Notice>
    );
  }
  if (!held && !out) return <Gone gameId={gameId} />;
  if (view === null || store === null) {
    return (
      <Loading what="Joining the game…" slow skeleton="panel" testId={bgTestid.connecting}>
        <p className="auth-hint">
          <ConnectionLine state={connection} full={full} onReconnect={connect} testids={CONNECTION} />
        </p>
      </Loading>
    );
  }

  const lobby = over ? (end?.lobby ?? null) : null;
  const ways = end?.ranked === true
    ? { onAgain: again, againLabel: t("Play again") }
    : lobby === null
      ? {}
      : {
          onAgain: () => {
            navigate(paths.battlegroundsLobby(lobby));
          },
          againLabel: t("Back to your lobby {code}", { code: lobby }),
        };
  return (
    <WayOutContext.Provider value={wayOut}>
      <BattlegroundsContext.Provider value={store}>
        <BattlegroundsScreen
          {...ways}
          onLeave={() => {
            navigate(paths.battlegrounds);
          }}
          result={<RatingChange end={end} />}
        />
      </BattlegroundsContext.Provider>
      {connection === "open" || !held ? null : (
        <p className="bg-offline">
          <ConnectionLine state={connection} full={full} onReconnect={connect} testids={CONNECTION} />
        </p>
      )}
      {leaving !== null && (
        <Dialog
          role="alertdialog"
          testid={bgTestid.leaveDialog}
          title={t("Leave the game?")}
          description={t("It goes on without you. After {seconds} seconds a bot plays your seat until you come back. If you concede, you're out at once, in the lowest place left.", {
            seconds: formatNumber(DISCONNECT_GRACE_SECONDS),
          })}
          onClose={() => {
            setLeaving(null);
          }}
          cancel={{ label: t("Stay"), kind: "primary", testid: bgTestid.stay }}
          actions={[
            { label: t("Leave"), kind: "secondary", testid: bgTestid.leaveNow, onClick: leaving.leave },
            {
              label: t("Concede"),
              kind: "danger",
              testid: bgTestid.giveUp,
              onClick: () => {
                setLeaving(null);
                store.act({ type: "concede" });
              },
            },
          ]}
        />
      )}
    </WayOutContext.Provider>
  );
}
