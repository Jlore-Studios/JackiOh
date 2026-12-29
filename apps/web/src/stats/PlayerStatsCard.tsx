// "Your table" (R639): the device's own totals, no card the player was not shown. R1584000: one stat at a time,
// loaded only when there is one, so the first screen stays light. R1743000: 35 stats, none about a token. Its one
// request is R1583000's, for the Pocket Pick's play rates; it sends nothing of the tally.

import { lazy, Suspense, type ReactElement } from "react";

import { landingTestid } from "../auth/testids.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import type { RandomSource } from "../routes/landingFan.ts";
import { recordLine } from "./recordLine.ts";
import { usePlayerStats } from "./store.ts";

const DrawnStats = lazy(() => import("./DrawnStats.tsx").then((module) => ({ default: module.DrawnStats })));

export type PlayerStatsCardProps = {
  reduced: boolean;
  random: RandomSource;
};

export function PlayerStatsCard({ reduced, random }: PlayerStatsCardProps): ReactElement | null {
  useLocale();
  const stats = usePlayerStats();
  if (stats.games === 0) return null;

  // With no card to show, the record alone (R1584000).
  const record = <p className="landing-stats-record">{recordLine(stats)}</p>;

  return (
    <section className="landing-stats" data-testid={landingTestid.stats} aria-labelledby="landing-stats-title">
      <h2 id="landing-stats-title" className="landing-how-title">
        {t("Your table")}
      </h2>
      <Suspense fallback={record}>
        <DrawnStats stats={stats} reduced={reduced} random={random} record={record} />
      </Suspense>
    </section>
  );
}
