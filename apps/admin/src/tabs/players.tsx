// Players tab (order 65, R6080000). It reads only on a dev's submit or click, never on `revision`.

import type { ReactElement } from "react";

import { Players as PlayersSection } from "../Players.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function PlayersTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/players" data-testid={testids.overviewTile("players")}>
        Players
      </a>
      <p className="note">Find a player by username and list their matches.</p>
    </div>
  );
}

function PlayersPanel({ api }: TabPanelProps): ReactElement {
  return <PlayersSection api={api} />;
}

export const tab: Tab = { id: "players", title: "Players", order: 65, Tile: PlayersTile, Panel: PlayersPanel };
