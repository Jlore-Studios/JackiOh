// The Games panel of /stats (§9.11, R1994000) for the match type shown: the first player's win share of the
// decided games with its margin, no draw figure (R2567000); the median game's length and the share that reach
// fatigue, nothing of the set traps (R2446000). No data source or gate (R661); never the fixed top (R1646000).

import { useEffect, useState, type ReactElement } from "react";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getGameStats, type PublicStatsGamesResponse } from "../net/api.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { readSession } from "../net/session.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { askAgain } from "./LoadProgress.tsx";
import { statsTestid } from "./testids.ts";

/** Unit conversion, not configuration: a share of 0..1 as a percentage. */
const PERCENT = 100;

export function GamesPanel({ patch, mode }: { patch: string; mode: string }): ReactElement {
  const [data, setData] = useState<PublicStatsGamesResponse | null>(null);
  /** Bumped by Try again, to load the figures again. */
  const [attempt, setAttempt] = useState(0);
  // Loading until the read asked for now settles; it failed when that read did.
  const asked = `${patch}\n${mode}\n${attempt}`;
  const [settled, setSettled] = useState<{ asked: string; failed: ReadFailure | null } | null>(null);
  const loading = settled?.asked !== asked;
  const error = loading ? null : settled.failed;

  useLocale();

  useEffect(() => {
    let canceled = false;
    const controller = new AbortController();

    // R4677000: the signed-in token, when there is one, so a dev account reads every patch.
    const token = readSession()?.accessToken ?? null;
    getGameStats({ patch: patch || undefined, mode: mode || undefined, token, signal: controller.signal })
      .then((res) => {
        if (canceled) return;
        setData(res);
        setSettled({ asked, failed: null });
      })
      .catch((cause: unknown) => {
        if (canceled) return;
        // R5348000: a read that found no answer in time while the server still loads asks again (R5186000).
        void askAgain(cause).then((again) => {
          if (canceled) return;
          if (again) {
            setAttempt((before) => before + 1);
            return;
          }
          setSettled({ asked, failed: readFailureOf(cause) });
        });
      });

    return () => {
      canceled = true;
      controller.abort();
    };
  }, [patch, mode, asked]);

  const figures = data?.figures ?? null;
  // The figures to show, none below the sample floor.
  const shown = data !== null && figures !== null && figures.games >= data.minSample ? figures : null;

  return (
    <section className="stats-games-panel" data-testid={statsTestid.gamesPanel}>
      <h2 className="stats-games-title">{t("Game figures")}</h2>
      {loading ? (
        <Skeleton variant="rows" label={t("Loading game figures…")} />
      ) : error !== null ? (
        <LoadFailed
          compact
          what={t("The game figures didn't load.")}
          failure={error}
          retryTestId={statsTestid.gamesRetry}
          onRetry={() => setAttempt((before) => before + 1)}
        />
      ) : (
        <>
          {shown === null ? (
            <p className="stats-games-status" data-testid={statsTestid.gamesFew}>
              {t("Not enough games on this patch yet.")}
            </p>
          ) : (
            <ul className="stats-games-lines">
              <li>
                {shown.firstShare === null
                  ? t("First player wins: unknown, no game was won")
                  : t("First player wins {share}% of decided games (±{margin})", {
                      share: formatNumber(Math.round(shown.firstShare * PERCENT)),
                      margin: formatNumber(Math.round(((shown.firstHigh - shown.firstLow) / 2) * PERCENT)),
                    })}
              </li>
              <li>
              {shown.turnQuartiles[1] === 1
                ? t("Median {turns} turn", { turns: formatNumber(1) })
                : t("Median {turns} turns", { turns: formatNumber(shown.turnQuartiles[1]) })}
            </li>
              {shown.fatigueShare !== null && (
                <li>{t("{share}% of games reach fatigue", { share: formatNumber(Math.round(shown.fatigueShare * PERCENT)) })}</li>
              )}
            </ul>
          )}
        </>
      )}
    </section>
  );
}
