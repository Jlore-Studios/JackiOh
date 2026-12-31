// The switch between the games a page has a part for (R10561000, R10561001): `/stats`' and the Almanac's.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { navigate, type GameName } from "../net/navigate.ts";
import { Segmented } from "../tabs/index.ts";

export const gameTabsTestid = {
  root: "game-tabs",
  game: (game: GameName): string => `game-tab-${game}`,
} as const;

function gameWord(game: GameName): string {
  switch (game) {
    case "cards":
      return t("Card game");
    case "battlegrounds":
      return t("Battlegrounds");
    case "jlards":
      return t("Jlore Jlards");
    case "infinite-assault":
      return t("Infinite Assault");
    case "dungeon":
      return t("Dungeon run");
  }
}

export type GameTabsProps = { games: readonly GameName[]; shown: GameName; pathOf: (game: GameName) => string };

/** The address names the game, and a press changes it in place. */
export function GameTabs({ games, shown, pathOf }: GameTabsProps): ReactElement {
  useLocale();
  return (
    <Segmented
      label={t("Mode")}
      testId={gameTabsTestid.root}
      className="game-tabs"
      value={shown}
      onChange={(game) => {
        navigate(pathOf(game), { replace: true });
      }}
      options={games.map((game) => ({ value: game, label: gameWord(game), testId: gameTabsTestid.game(game) }))}
    />
  );
}
