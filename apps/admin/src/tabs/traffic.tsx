// Traffic tab (order 90).

import type { ReactElement } from "react";

import { Traffic as TrafficSection } from "../Traffic.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function TrafficTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/traffic" data-testid={testids.overviewTile("traffic")}>
        Traffic
      </a>
      <p className="note">Cloudflare&apos;s counts: requests, visits, workers and containers.</p>
    </div>
  );
}

function TrafficPanel({ api, revision, working, run }: TabPanelProps): ReactElement {
  return <TrafficSection api={api} revision={revision} working={working} run={run} />;
}

export const tab: Tab = { id: "traffic", title: "Traffic", order: 90, Tile: TrafficTile, Panel: TrafficPanel };
