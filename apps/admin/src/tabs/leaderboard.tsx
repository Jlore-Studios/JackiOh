// Leaderboard tab (order 60): the Leaderboard section as it is.

import type { ReactElement } from "react";

import { Leaderboard as LeaderboardSection } from "../Leaderboard.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function LeaderboardTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/leaderboard" data-testid={testids.overviewTile("leaderboard")}>
        Leaderboard
      </a>
      <p className="note">Every row of either ladder, people and bots.</p>
    </div>
  );
}

function LeaderboardPanel({ api, revision, working, run }: TabPanelProps): ReactElement {
  return <LeaderboardSection api={api} revision={revision} working={working} run={run} />;
}

export const tab: Tab = {
  id: "leaderboard",
  title: "Leaderboard",
  order: 60,
  Tile: LeaderboardTile,
  Panel: LeaderboardPanel,
};
