// `/watch/:id?friend=<id>&battlegrounds=1` (R9939001): a friend's live Battlegrounds game over the watch socket, on the
// screen a player who is out has (`Spectator.tsx`). The viewer has no seat in it, so there is no place of theirs to
// show and Leave is the one way out. Who may be watched, and whom it moves on to, is the server's (CLAUDE.md rule 7).

import type { ReactElement, ReactNode } from "react";

import { SPECTATE_DELAY_MS } from "@jackioh/server-config";

import { BoardLinesContext } from "../audio/boardLines.ts";
import { FullFacesFramed } from "../cards/fullArt.ts";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import ConnectionLine, { type ConnectionLineTestids } from "../game/ConnectionLine.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { followInApp } from "../routes/nav.tsx";
import { Loading, ShellPanel } from "../shell/Loading.tsx";
import { watchTestid } from "../together/testids.ts";
import { BattlegroundsMusic } from "./BattlegroundsMusic.tsx";
import { FinalScreen } from "./FinalScreen.tsx";
import { Spectator } from "./Spectator.tsx";
import { useOnlineGame } from "./online.ts";
import { useFightLines } from "./sound/useBattlegroundsSound.ts";
import { BattlegroundsContext, NO_SEAT, SpectatorContext } from "./store.ts";
import { bgTestid } from "./testids.ts";
import "./battlegrounds.css";
import "./places.css";
import "./between.css";

const CONNECTION: ConnectionLineTestids = { status: watchTestid.status, reconnect: watchTestid.reconnect, playHere: watchTestid.reconnect };

const toFriends = (): void => {
  navigate(paths.together);
};

function Notice({ testid, words, children }: { testid: string; words: string; children?: ReactNode }): ReactElement {
  return (
    <ShellPanel>
      <p className="notice" data-testid={testid} role="alert">
        {words}
      </p>
      <div className="row">
        {children}
        <a className="button-secondary" href={paths.together} data-testid={watchTestid.back} onClick={followInApp(paths.together)}>
          {t("Back to Friends")}
        </a>
      </div>
    </ShellPanel>
  );
}

export type BattlegroundsWatchProps = { gameId: string; friendId: string; token: string };

export default function BattlegroundsWatch({ gameId, friendId, token }: BattlegroundsWatchProps): ReactElement {
  useLocale();
  const { connection, full, table, store, connect } = useOnlineGame(gameId, token, undefined, friendId);
  const lines = useFightLines();
  const behind = Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND);

  function screen(): ReactElement {
    // The server closes the watch once the end is told, so the end comes before what the socket says.
    if (table?.view.phase === "over" && store !== null) {
      return (
        <SpectatorContext.Provider value={NO_SEAT}>
          <BattlegroundsContext.Provider value={store}>
            <div className="bg-screen" data-testid={bgTestid.screen}>
              <FinalScreen onLeave={toFriends} />
            </div>
          </BattlegroundsContext.Provider>
        </SpectatorContext.Provider>
      );
    }
    if (connection === "refused") {
      return <Notice testid={watchTestid.refused} words={t("You can't watch this game. It may be over or full, or you may no longer be friends.")} />;
    }
    if (connection === "elsewhere") {
      return (
        <Notice testid={watchTestid.elsewhere} words={t("This game is open in another tab or on another device.")}>
          <button type="button" className="button-primary" data-testid={watchTestid.reconnect} onClick={connect}>
            {t("Watch here")}
          </button>
        </Notice>
      );
    }
    if (connection === "closed") {
      return <Notice testid={watchTestid.gone} words={t("This game can no longer be reached. It may be over, or the connection gave up.")} />;
    }
    const line = <ConnectionLine state={connection} full={full} onReconnect={connect} testids={CONNECTION} />;
    if (store === null) {
      return (
        <Loading what="Joining as a watcher…" slow testId={watchTestid.waiting}>
          <p className="auth-hint">{t("What you watch runs {seconds} seconds behind the game.", { seconds: formatNumber(behind) })}</p>
          <p className="auth-hint">{line}</p>
        </Loading>
      );
    }
    return (
      <>
        <BattlegroundsContext.Provider value={store}>
          <BoardLinesContext.Provider value={lines}>
            <Spectator seatless onLeave={toFriends} result={<p>{t("{seconds} s behind", { seconds: formatNumber(behind) })}</p>} />
          </BoardLinesContext.Provider>
        </BattlegroundsContext.Provider>
        {connection === "open" ? null : <p className="bg-offline">{line}</p>}
      </>
    );
  }

  return (
    <div className="watch-root" data-testid={watchTestid.screen} data-connection={connection}>
      {/* First, so it holds the music before a fight's board asks for its own (R9953000). */}
      {store !== null && (
        <BattlegroundsContext.Provider value={store}>
          <BattlegroundsMusic />
        </BattlegroundsContext.Provider>
      )}
      <FullFacesFramed>{screen()}</FullFacesFramed>
    </div>
  );
}
