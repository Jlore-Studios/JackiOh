// R5481000: /stats' header chip "Last updated {hours} hours ago", how long ago the server loaded the card
// statistics every tab shows. The server works out the age (`loadedAgoMs` on `GET /api/stats/loading`, in ms)
// so a client whose clock is off still prints the right hours (CLAUDE.md rule 7: the moment is the server's);
// the page asks on mount and, while a load runs or for `STATS_LAST_UPDATED_IDLE_ASKS` answers with neither a load
// nor an age, every `STATS_LOADING_POLL_MS`, then counts on from the answer with its own clock and never asks again.
// R3205000: a hidden tab sends no ask and draws no tick; showing the tab reads once and draws the caught-up hours.

import { type ReactElement, useEffect, useState } from "react";

import { pollWhileVisible } from "../game/net.ts";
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

  // R3205000: the ask holds nothing the server expires, so a hidden tab sends nothing and reads once
  // when it shows again. The tick below stays a guarded interval: it is a local redraw, not a read, and
  // must not go quiet on an idle tab the way `pollWhileVisible` does (R4691001).
  useEffect(() => {
    const controller = new AbortController();
    let idle = 0;
    let reading = false;
    let stopped = false;
    let retryAt = 0;
    let stopPoll: (() => void) | null = null;
    const ask = async (): Promise<void> => {
      if (reading || stopped || controller.signal.aborted) return;
      // A failed ask waits `STATS_LAST_UPDATED_RETRY_MS` before it tries again; ticks inside the wait send nothing.
      if (Date.now() < retryAt) return;
      reading = true;
      try {
        const answer = await getStatsLoading(controller.signal);
        if (controller.signal.aborted || stopped) return;
        // A load that runs is waited out. With no load and no age, the page's own reads may be about to start one:
        // wait a bounded while (a server with nothing stale never loads), then stop asking.
        if (!answer.loading && typeof answer.loadedAgoMs === "number") {
          const at = Date.now();
          setHeard({ agoMs: answer.loadedAgoMs, at });
          setNow(at);
          stopped = true;
          stopPoll?.();
          return;
        }
        if (answer.loading) {
          idle = 0;
          retryAt = 0;
        } else {
          idle += 1;
          if (idle >= STATS_LAST_UPDATED_IDLE_ASKS) {
            stopped = true;
            stopPoll?.();
            return;
          }
        }
      } catch {
        if (controller.signal.aborted || stopped) return;
        retryAt = Date.now() + STATS_LAST_UPDATED_RETRY_MS;
      } finally {
        reading = false;
      }
    };
    // A page that starts hidden reads at its mount, as every poll does, and then nothing until it shows.
    // The poll is armed before the mount's read so an answer that stops the asking stops it too.
    stopPoll = pollWhileVisible(() => {
      void ask();
    }, STATS_LOADING_POLL_MS);
    void ask();
    return () => {
      stopped = true;
      controller.abort();
      stopPoll?.();
    };
  }, []);

  const counting = heard !== null;
  useEffect(() => {
    if (!counting) return undefined;
    const interval = setInterval(() => {
      // R3205000: a hidden tab's tick draws nothing; showing the tab draws the caught-up hours at once.
      // A bare `visibilitychange` wake, not `pageWake`: an `online` wake would draw with nobody looking.
      if (document.visibilityState === "hidden") return;
      setNow(Date.now());
    }, STATS_LAST_UPDATED_TICK_MS);
    const onShow = (): void => {
      if (document.visibilityState === "visible") setNow(Date.now());
    };
    document.addEventListener("visibilitychange", onShow);
    return () => {
      clearInterval(interval);
      document.removeEventListener("visibilitychange", onShow);
    };
  }, [counting]);

  if (heard === null) return null;
  return (
    <span className="stats-current-patch" data-testid={statsTestid.lastUpdated}>
      {t("Last updated {hours} hours ago", { hours: lastUpdatedHours(heard.agoMs + Math.max(0, now - heard.at)) })}
    </span>
  );
}
