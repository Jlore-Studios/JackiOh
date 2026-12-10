// Overview: a tile per tab, plus the Server status. Tiles read nothing.

import type { ReactElement } from "react";

import { Awake } from "./Awake.tsx";
import type { Tab, TabPanelProps } from "./tabs.ts";
import { testids } from "./testids.ts";

type TileModule = { tab: Tab };

const found = import.meta.glob<TileModule>("./tabs/*.tsx", { eager: true });

const tiles = Object.values(found)
  .map((module) => module.tab)
  .sort((a, b) => a.order - b.order);

export function Overview({ api, revision, working, run }: TabPanelProps): ReactElement {
  return (
    <>
      <section data-testid={testids.overview} aria-label="Overview">
        <h2>Overview</h2>
        <div className="cards">
          {tiles.map((tab) => (
            <tab.Tile key={tab.id} />
          ))}
        </div>
      </section>
      <Awake api={api} revision={revision} working={working} run={run} />
    </>
  );
}
