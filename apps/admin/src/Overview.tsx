// The first tab: one tile per tab that has one (`Tab.Tile`, tabs.ts), in the tabs' order. A tile's reads run
// only while Overview is open.

import { useId, type ReactElement } from "react";

import { TABS, type TabProps } from "./tabs.ts";
import { testids } from "./testids.ts";

export const OVERVIEW = "overview";

const TILES = TABS.flatMap(({ id, Tile }) => (Tile === undefined ? [] : [{ id, Tile }]));

export function Overview(props: TabProps): ReactElement {
  const ids = useId();
  return (
    <section data-testid={testids.overview} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Overview</h2>
      <div className="cards">
        {TILES.map(({ id, Tile }) => (
          <div className="card" key={id} data-testid={testids.tile} data-tab={id}>
            <Tile {...props} />
          </div>
        ))}
      </div>
    </section>
  );
}
