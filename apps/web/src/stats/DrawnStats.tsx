// The stats of "Your table" (R1584000): chosen, worded and staged one at a time. A chunk of its own (#3499), which
// PlayerStatsCard.tsx loads once the device holds a game.

import { lazy, Suspense, useEffect, useMemo, useState, type ReactElement } from "react";

import type { RandomSource } from "../routes/landingFan.ts";
import { WhenEngineReady } from "../wasm/WhenEngineReady.tsx";
import { useEngineLoad } from "../wasm/useEngineReady.ts";
import type { PlayerStats } from "./model.ts";
import { loadPocketPick, type PocketPick } from "./pocketPick.ts";
import { pocketStat, showcaseStats } from "./showcase.ts";

const StatShowcase = lazy(() => import("./StatShowcase.tsx").then((module) => ({ default: module.StatShowcase })));

/** R1583000: the Pocket Pick for this tally, null until the play rates answer and when they name none. */
function usePocketPick(stats: PlayerStats): PocketPick | null {
  const [pick, setPick] = useState<PocketPick | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    let live = true;
    void loadPocketPick(stats, controller.signal).then((found) => {
      if (live) setPick(found);
    });
    return () => {
      live = false;
      controller.abort();
    };
  }, [stats]);
  return pick;
}

export type DrawnStatsProps = {
  stats: PlayerStats;
  reduced: boolean;
  random: RandomSource;
  /** What stands while there is no stat to show. */
  record: ReactElement;
};

export function DrawnStats({ stats, reduced, random, record }: DrawnStatsProps): ReactElement {
  const pocket = usePocketPick(stats);
  // #4180: `showcaseStats` reads the module's catalog, so nothing is drawn until it is in; the
  // showcase below already waits for it in `WhenEngineReady` (#778).
  const engine = useEngineLoad();
  const { ready } = engine;
  const drawn = useMemo(() => (ready ? showcaseStats(stats, null, random) : []), [stats, random, ready]);
  const showcase = useMemo(() => [...drawn, ...pocketStat(stats, pocket)], [drawn, stats, pocket]);

  // #7429: a failed load keeps the record; the fan above says so and its Try again redraws this too.
  if (showcase.length === 0 || engine.failed) return record;
  // The showcase draws a card's face, which the module works out: the record stands until it is in (#778).
  return (
    <WhenEngineReady fallback={record}>
      {() => (
        <Suspense fallback={record}>
          <StatShowcase stats={showcase} reduced={reduced} random={random} />
        </Suspense>
      )}
    </WhenEngineReady>
  );
}
