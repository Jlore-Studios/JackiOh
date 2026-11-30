// R5481000: /stats' header chip "Last updated {hours} hours ago", how long ago the server loaded the card
// statistics every tab shows. The server works out the age (`loadedAgoMs` on `GET /api/stats/loading`, in ms)
// so a client whose clock is off still prints the right hours (CLAUDE.md rule 7: the moment is the server's);
// the page asks on mount and, while a load runs or for `STATS_LAST_UPDATED_IDLE_ASKS` answers with neither a load
// nor an age, every `STATS_LOADING_POLL_MS`, then counts on from the answer with its own clock and never asks again.

import { type ReactElement, useEffect, useState } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";
import { getStatsLoading } from "../net/api.ts";
import {
  STATS_LAST_UPDATED_DIGITS,
  STATS_LAST_UPDATED_IDLE_ASKS,
  STATS_LAST_UPDATED_RETRY_MS,
  STATS_LAST_UPDATED_TICK_MS,
  STATS_LOADING_POLL_MS,
  STATS_MS_PER_HOUR,
} from "./config.ts";
import { statsTestid } from "./testids.ts";

/** The hours `agoMs` is, to `STATS_LAST_UPDATED_DIGITS` decimal places, as the locale writes them. */
export function lastUpdatedHours(agoMs: number): string {
  return formatNumber(agoMs / STATS_MS_PER_HOUR, {
    minimumFractionDigits: STATS_LAST_UPDATED_DIGITS,
    maximumFractionDigits: STATS_LAST_UPDATED_DIGITS,
  });
}

export function LastUpdated(): ReactElement | null {
  const [heard, setHeard] = useState<{ agoMs: number; at: number } | null>(null);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    let idle = 0;
    const ask = async (): Promise<void> => {
      try {
        const answer = await getStatsLoading(controller.signal);
        if (controller.signal.aborted) return;
        // A load that runs is waited out. With no load and no age, the page's own reads may be about to start one:
        // wait a bounded while (a server with nothing stale never loads), then stop asking.
        if (!answer.loading && typeof answer.loadedAgoMs === "number") {
          const at = Date.now();
          setHeard({ agoMs: answer.loadedAgoMs, at });
          setNow(at);
          return;
        }
        if (answer.loading) idle = 0;
        else {
          idle += 1;
          if (idle >= STATS_LAST_UPDATED_IDLE_ASKS) return;
        }
        timer = setTimeout(() => void ask(), STATS_LOADING_POLL_MS);
      } catch {
        if (controller.signal.aborted) return;
        timer = setTimeout(() => void ask(), STATS_LAST_UPDATED_RETRY_MS);
      }
    };
    void ask();
    return () => {
      controller.abort();
      if (timer !== undefined) clearTimeout(timer);
    };
  }, []);

  const counting = heard !== null;
  useEffect(() => {
    if (!counting) return undefined;
    const interval = setInterval(() => {
      setNow(Date.now());
    }, STATS_LAST_UPDATED_TICK_MS);
    return () => {
      clearInterval(interval);
    };
  }, [counting]);

  if (heard === null) return null;
  return (
    <span className="stats-current-patch" data-testid={statsTestid.lastUpdated}>
      {t("Last updated {hours} hours ago", { hours: lastUpdatedHours(heard.agoMs + Math.max(0, now - heard.at)) })}
    </span>
  );
}
