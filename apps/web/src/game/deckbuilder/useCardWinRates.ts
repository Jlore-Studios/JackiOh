// The live card win rates a pool sorts by (R377), shared by the deck editor and the Almanac.
// Until they arrive, and after a failed fetch, the pool is in its tie-break order (cost, then name,
// filters.ts's `sortPool`); the browse pane says so (CardBrowser.tsx) rather than pass it off as
// the win-rate order.

import { useCallback, useEffect, useState } from "react";

import { getCardStats, retryAfterMsOf } from "../../net/api.ts";
import { askAgain } from "../../stats/LoadProgress.tsx";
import type { CardWinRateInfo, SortKey } from "./filters.ts";

export type WinRatesStatus = "idle" | "loading" | "ready" | "failed";

export type CardWinRates = {
  /** Each card's win rate; `null` until a fetch succeeds. */
  rates: Map<string, CardWinRateInfo> | null;
  status: WinRatesStatus;
  retry: () => void;
  /** A rate limit's stated wait (R192), holding the retry; absent when the read did not state one. */
  retryAfterMs?: number;
};

/**
 * Each card's win rate, fetched the first time the pool is sorted by it and kept from then on. An
 * unreachable fetch is asked again while the server loads the statistics (R5449000); another failure
 * is asked again by `retry`, or by leaving the win-rate sort and coming back to it.
 */
export function useCardWinRates(sortKey: SortKey): CardWinRates {
  const [rates, setRates] = useState<Map<string, CardWinRateInfo> | null>(null);
  const [failed, setFailed] = useState(false);
  const [retryAfterMs, setRetryAfterMs] = useState<number | undefined>(undefined);
  const [attempt, setAttempt] = useState(0);
  const wanted = sortKey === "winRate";

  // Leaving the win-rate sort forgets a failure, so coming back asks again.
  if (!wanted && failed) {
    setFailed(false);
    setRetryAfterMs(undefined);
  }

  useEffect(() => {
    if (!wanted) return undefined;
    if (rates !== null || failed) return undefined;
    let canceled = false;
    getCardStats()
      .then((res) => {
        if (canceled) return;
        const map = new Map<string, CardWinRateInfo>();
        for (const card of res.cards) {
          map.set(card.id, { winRate: card.winRate, hasEnoughGames: card.hasEnoughGames });
        }
        setRates(map);
      })
      .catch((cause: unknown) => {
        if (canceled) return;
        // R5449000: every read of the kept snapshot follows R5186000 while the server loads it.
        void askAgain(cause).then((again) => {
          if (canceled) return;
          if (again) setAttempt((before) => before + 1);
          else {
            setFailed(true);
            setRetryAfterMs(retryAfterMsOf(cause) ?? undefined);
          }
        });
      });
    return () => {
      canceled = true;
    };
  }, [wanted, rates, failed, attempt]);

  const retry = useCallback(() => {
    setFailed(false);
    setRetryAfterMs(undefined);
  }, []);

  const status: WinRatesStatus = rates !== null ? "ready" : !wanted ? "idle" : failed ? "failed" : "loading";
  return { rates, status, retry, retryAfterMs };
}
