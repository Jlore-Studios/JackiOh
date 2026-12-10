// Live tab (order 10).

import type { ReactElement } from "react";

import { Live } from "../Live.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function LiveTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/live" data-testid={testids.overviewTile("live")}>
        Live
      </a>
      <p className="note">The games in play, people online and each queue, now.</p>
    </div>
  );
}

function LivePanel({ api }: TabPanelProps): ReactElement {
  return <Live api={api} />;
}

export const tab: Tab = { id: "live", title: "Live", order: 10, Tile: LiveTile, Panel: LivePanel };
