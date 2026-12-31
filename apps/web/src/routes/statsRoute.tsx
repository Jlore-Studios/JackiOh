// `/stats`: every game's statistics, one at a time (R10561000). The card game's is `stats.tsx`; Battlegrounds' and the
// Dungeon run's keep their own screens, each a chunk of its own, and all three draw one switch under their header.

import type { ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import { askBattlegroundsOpen } from "../net/battlegrounds.ts";
import { useBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { useModeOpen } from "../net/modeOpen.ts";
import { GAME_PARAM, statsPath, useSearch, type GameName } from "../net/navigate.ts";
import { Loading, ShellPanel } from "../shell/Loading.tsx";
import { GameTabs } from "./GameTabs.tsx";
import { routeChunk } from "./routeChunk.tsx";
import CardStats from "./stats.tsx";

const battlegrounds = routeChunk(() => import("../battlegrounds/Statistics.tsx"));
const dungeon = routeChunk(() => import("../dungeon/DungeonStatsPage.tsx"));

export default function StatsRoute({ signedIn }: { signedIn: boolean }): ReactElement {
  const asked = new URLSearchParams(useSearch()).get(GAME_PARAM);
  const forBattlegrounds = asked === "battlegrounds";
  // Signed in, the account's own read says it, unless the page waits on the answer.
  const { open, failure, retry } = useModeOpen(useBattlegroundsOpen(), askBattlegroundsOpen, forBattlegrounds || !signedIn);
  const shown: GameName = asked === "dungeon" ? "dungeon" : forBattlegrounds && open !== false ? "battlegrounds" : "cards";
  if (shown === "battlegrounds" && open === null) {
    if (failure === null) return <Loading what="Loading…" slow skeleton="panel" />;
    return (
      <ShellPanel>
        <LoadFailed what={t("This page didn't load.")} failure={failure} onRetry={retry} />
      </ShellPanel>
    );
  }
  const games = <GameTabs games={open === true ? ["cards", "battlegrounds", "dungeon"] : ["cards", "dungeon"]} shown={shown} pathOf={statsPath} />;
  switch (shown) {
    case "battlegrounds":
      return <battlegrounds.Screen signedIn={signedIn} games={games} />;
    case "dungeon":
      return <dungeon.Screen games={games} />;
    default:
      return <CardStats games={games} />;
  }
}
