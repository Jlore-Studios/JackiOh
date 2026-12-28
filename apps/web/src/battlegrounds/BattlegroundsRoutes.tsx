// #9262: everything under `/battlegrounds`, one chunk that `main.tsx` opens. R9262000: a missing page like any other
// where the server has the mode closed. The gates and the 404 are the app's, handed in: its module is no other's import.

import { useEffect, useLayoutEffect, useState, type ComponentType, type ReactElement, type ReactNode } from "react";

import { sessionKeyOf } from "../auth/redirect.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import type { GatedProps } from "../main.tsx";
import { askBattlegroundsOpen } from "../net/battlegrounds.ts";
import { useBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { battlegroundsGameIdOf, battlegroundsLobbyCodeOf, paths } from "../net/navigate.ts";
import { keepBattlegroundsLink } from "../net/roomLinkShare.ts";
import { routeChunk } from "../routes/routeChunk.tsx";
import { HomeLink, Loading, ShellPanel } from "../shell/Loading.tsx";
import { shellTestid } from "../auth/testids.ts";
import CustomLobby from "./CustomLobby.tsx";
import Door from "./Door.tsx";
import HowToPlay from "./HowToPlay.tsx";

/** The board's code comes with a game alone. */
const game = routeChunk(() => import("./BattlegroundsRoute.tsx"));
const leaderboard = routeChunk(() => import("./Leaderboard.tsx"));
const statistics = routeChunk(() => import("./Statistics.tsx"));

export type BattlegroundsRoutesProps = {
  path: string;
  signedIn: boolean;
  Gated: ComponentType<GatedProps>;
  EngineGate: ComponentType<{ children: ReactNode }>;
  NotFound: ComponentType<{ path: string }>;
};

export default function BattlegroundsRoutes({ path, signedIn, Gated, EngineGate, NotFound }: BattlegroundsRoutesProps): ReactElement {
  const open = useBattlegroundsOpen();
  // A screen once shown stays: closing the mode ends no game (BG17).
  const [shown, setShown] = useState(open === true);
  if (open === true && !shown) setShown(true);
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const asking = open === null && failure === null;
  useEffect(() => {
    if (!asking) return undefined;
    const request = new AbortController();
    askBattlegroundsOpen(request.signal).catch((cause: unknown) => {
      if (!request.signal.aborted) setFailure(readFailureOf(cause));
    });
    return () => {
      request.abort();
    };
  }, [asking]);
  const lobby = battlegroundsLobbyCodeOf(path);
  const linked = shown && !signedIn ? lobby : null;
  useLayoutEffect(() => {
    if (linked !== null) keepBattlegroundsLink(linked);
  }, [linked]);
  const gameId = battlegroundsGameIdOf(path);
  useEffect(() => {
    if (gameId !== null) void game.load().catch(() => undefined);
  }, [gameId]);

  if (!shown) {
    if (open === false) return <NotFound path={path} />;
    if (failure === null) return <Loading what="Loading…" slow skeleton="panel" />;
    return (
      <ShellPanel>
        <LoadFailed
          what={t("This page didn't load.")}
          failure={failure}
          onRetry={() => {
            setFailure(null);
          }}
        >
          <HomeLink testId={shellTestid.home} />
        </LoadFailed>
      </ShellPanel>
    );
  }
  if (path === paths.battlegroundsHowTo) {
    return (
      <EngineGate>
        <HowToPlay />
      </EngineGate>
    );
  }
  if (path === paths.battlegroundsStats) {
    return (
      <EngineGate>
        <statistics.Screen signedIn={signedIn} />
      </EngineGate>
    );
  }
  if (path === paths.battlegroundsLeaderboard) return <Gated>{() => <leaderboard.Screen />}</Gated>;
  if (path === paths.battlegrounds && !signedIn) return <Door signedIn={false} />;
  return (
    <Gated engine>
      {(account) => (
        <EngineGate>
          {gameId !== null ? (
            <game.Screen key={sessionKeyOf(account.token)} gameId={gameId} token={account.token} />
          ) : lobby !== null ? (
            <CustomLobby key={sessionKeyOf(account.token)} code={lobby.toUpperCase()} />
          ) : (
            <Door signedIn />
          )}
        </EngineGate>
      )}
    </Gated>
  );
}
