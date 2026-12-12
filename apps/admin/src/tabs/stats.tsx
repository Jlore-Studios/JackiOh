// Statistics tab (order 20, R6026000).

import type { ReactElement } from "react";

import { Stats as StatsSection } from "../Stats.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function StatsTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/stats" data-testid={testids.overviewTile("stats")}>
        Statistics
      </a>
      <p className="note">Games, peaks, players, times and the economy by day.</p>
    </div>
  );
}

function StatsPanel({ api, revision, working, run }: TabPanelProps): ReactElement {
  return <StatsSection api={api} revision={revision} working={working} run={run} />;
}

export const tab: Tab = { id: "stats", title: "Statistics", order: 20, Tile: StatsTile, Panel: StatsPanel };
