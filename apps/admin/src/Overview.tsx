// Overview: the Server status (#6022) and a tile per tab. Each later part adds
// its own file under `src/tabs/` with a `Tile`, found here by the same eager
// glob as `tabs.ts`, so no two parts edit the same lines. Only this tab's reads
// issue: the tiles read nothing; the Server section reads awake alone.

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
