// #9262: everything under `/battlegrounds`, one chunk that `main.tsx` opens. R9262000: a missing page like any other
// where the server has the mode closed. The gates and the 404 are the app's, handed in: its module is no other's import.

import { useEffect, useLayoutEffect, useState, type ComponentType, type ReactElement, type ReactNode } from "react";

import { sessionKeyOf } from "../auth/redirect.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import type { GatedProps } from "../main.tsx";
import { askBattlegroundsOpen, type BattlegroundsPuzzleTier } from "../net/battlegrounds.ts";
import { useBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { useModeOpen } from "../net/modeOpen.ts";
import { battlegroundsGameIdOf, battlegroundsLobbyCodeOf, paths, statsPath, useSearch } from "../net/navigate.ts";
import { keepBattlegroundsLink } from "../net/roomLinkShare.ts";
import { KeptAddress } from "../routes/KeptAddress.tsx";
import { routeChunk } from "../routes/routeChunk.tsx";
import { HomeLink, Loading, ShellPanel } from "../shell/Loading.tsx";
import { shellTestid } from "../auth/testids.ts";
import CustomLobby from "./CustomLobby.tsx";
import Door, { SignedOutDoor, type AsGuestAtDoor } from "./Door.tsx";
import HowToPlay from "./HowToPlay.tsx";
import PuzzleList from "./PuzzleList.tsx";

/** The board's code comes with a game alone. */
const game = routeChunk(() => import("./BattlegroundsRoute.tsx"));
const leaderboard = routeChunk(() => import("./Leaderboard.tsx"));
/** The shop and the board, as a game's. */
const puzzle = routeChunk(() => import("./PuzzlePlay.tsx"));

/** The `?tier=` the puzzles play screen is of, or null for the list. */
function puzzleTierOf(search: string): BattlegroundsPuzzleTier | null {
  const tier = new URLSearchParams(search).get("tier");
  return tier === "easy" || tier === "medium" || tier === "hard" ? tier : null;
}

/** §18.15: the list draws without the engine (R9337000); one tier's play waits on it. */
function PuzzlesBranch({
  Gated,
  EngineGate,
}: {
  Gated: ComponentType<GatedProps>;
  EngineGate: ComponentType<{ children: ReactNode }>;
}): ReactElement {
  const search = useSearch();
  const tier = puzzleTierOf(search);
  if (tier === null) return <Gated>{() => <PuzzleList />}</Gated>;
  // Keyed by tier: a solved tier's log and verdict must not leak onto the next one.
  return (
    <Gated engine>
      {(account) => (
        <EngineGate key={sessionKeyOf(account.token)}>
          <puzzle.Screen key={tier} tier={tier} />
        </EngineGate>
      )}
    </Gated>
  );
}

export type BattlegroundsRoutesProps = {
  path: string;
  signedIn: boolean;
  Gated: ComponentType<GatedProps>;
  EngineGate: ComponentType<{ children: ReactNode }>;
  NotFound: ComponentType<{ path: string }>;
  /** R10421004. */
  asGuest: AsGuestAtDoor;
};

export default function BattlegroundsRoutes({ path, signedIn, Gated, EngineGate, NotFound, asGuest }: BattlegroundsRoutesProps): ReactElement {
  const { open, failure, retry } = useModeOpen(useBattlegroundsOpen(), askBattlegroundsOpen);
  // A screen once shown stays: closing the mode ends no game (BG17).
  const [shown, setShown] = useState(open === true);
  if (open === true && !shown) setShown(true);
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
          onRetry={retry}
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
  if (path === paths.battlegroundsStats) return <KeptAddress to={statsPath("battlegrounds")} />;
  if (path === paths.battlegroundsLeaderboard) return <Gated>{() => <leaderboard.Screen />}</Gated>;
  if (path === paths.battlegroundsPuzzles) return <PuzzlesBranch Gated={Gated} EngineGate={EngineGate} />;
  if (path === paths.battlegrounds && !signedIn) return <SignedOutDoor asGuest={asGuest} EngineGate={EngineGate} />;
  // R10421004: a lobby's link and a game are a guest's too, as a private lobby's and its match are.
  const guests = lobby !== null ? { guests: "ask" as const } : gameId !== null ? { guests: "resume" as const } : {};
  return (
    <Gated engine {...guests}>
      {(account) => (
        <EngineGate>
          {gameId !== null ? (
            <game.Screen key={sessionKeyOf(account.token)} gameId={gameId} token={account.token} />
          ) : lobby !== null ? (
            <CustomLobby key={sessionKeyOf(account.token)} code={lobby.toUpperCase()} token={account.token} />
          ) : (
            <Door />
          )}
        </EngineGate>
      )}
    </Gated>
  );
}
