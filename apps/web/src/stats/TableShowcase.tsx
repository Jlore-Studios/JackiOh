// R1584000: "Your table"'s showcase with the stats it steps through, one lazy chunk behind `PlayerStatsCard.tsx`, so
// neither the stats' words nor the stage is in the front screen's first load (#3499).

import { useMemo, type ReactElement } from "react";

import type { RandomSource } from "../routes/landingFan.ts";
import type { PlayerStats } from "./model.ts";
import type { PocketPick } from "./pocketPick.ts";
import { pocketStat, showcaseStats } from "./showcase.ts";
import { StatShowcase } from "./StatShowcase.tsx";

export type TableShowcaseProps = {
  stats: PlayerStats;
  pocket: PocketPick | null;
  reduced: boolean;
  random: RandomSource;
  /** What stands in when no stat has a card to show. */
  record: ReactElement;
};

export function TableShowcase({ stats, pocket, reduced, random, record }: TableShowcaseProps): ReactElement {
  // Apart from the pick's, which arrives later and must not draw the random ones again.
  const drawn = useMemo(() => showcaseStats(stats, null, random), [stats, random]);
  const showcase = useMemo(() => [...drawn, ...pocketStat(stats, pocket)], [drawn, stats, pocket]);
  return showcase.length === 0 ? record : <StatShowcase stats={showcase} reduced={reduced} random={random} />;
}
