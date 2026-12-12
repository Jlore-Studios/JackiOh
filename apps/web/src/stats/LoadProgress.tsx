// R5186000, R5219000: the server's load of the card statistics, as a bar and a line while a read waits on it.
// A bar that stands still reads as a page that stopped, so this one fills on the page's own clock on a curve
// that slows and never stops (R5219000). `GET /api/stats/loading` names the step and the time to expect. A read
// that times out while the server still reports a load asks again (`askAgain`), since the load goes on without it.

import { type ReactElement, useEffect, useState } from "react";

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { t } from "../i18n/i18n.ts";
import { ApiUnreachableError, getStatsLoading, type StatsLoading } from "../net/api.ts";
import {
  STATS_LOADING_AFTER_MS,
  STATS_LOADING_GUESS_MS,
  STATS_LOADING_POLL_MS,
  STATS_LOADING_SHARE_AT_EXPECTED,
  STATS_LOADING_SHARE_MAX,
  STATS_LOADING_TICK_MS,
} from "./config.ts";

const SECONDS_PER_MINUTE = 60;

/** A whole share as a percentage. */
const PERCENT = 100;

/**
 * R5219000: `t / (t + τ)` of `STATS_LOADING_SHARE_MAX`, with `τ` set so the bar stands at
 * `STATS_LOADING_SHARE_AT_EXPECTED` of it at `expectedMs` (or `STATS_LOADING_GUESS_MS`): ever slower, it never
 * reaches the end.
 */
export function loadShare(elapsedMs: number, expectedMs: number | null): number {
  const expected = expectedMs !== null && expectedMs > 0 ? expectedMs : STATS_LOADING_GUESS_MS;
  const tau = (expected * (1 - STATS_LOADING_SHARE_AT_EXPECTED)) / STATS_LOADING_SHARE_AT_EXPECTED;
  const elapsed = Math.max(0, elapsedMs);
  return (STATS_LOADING_SHARE_MAX * elapsed) / (elapsed + tau);
}

/** A duration in ms as minutes and seconds, `m:ss`. */
export function clockOf(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / MS_PER_SECOND));
  return `${String(Math.floor(seconds / SECONDS_PER_MINUTE))}:${String(seconds % SECONDS_PER_MINUTE).padStart(2, "0")}`;
}

/** What the load's step `step` (the server's `LoadStep`, in order from 1) is doing. */
function stepWords(step: number): string {
  const words = [t("Reading the games played"), t("Reading the card totals"), t("Working out the figures")];
  return words[Math.min(words.length, Math.max(1, step)) - 1] ?? "";
}

/** The step the server reports and the time so far against the time to expect; past it, almost done, not late (R5219000). */
export function loadWords(loading: StatsLoading | null, elapsedMs: number): string {
  const doing =
    loading !== null && loading.loading
      ? t("Step {step} of {steps}: {doing}", {
          step: String(loading.step),
          steps: String(loading.steps),
          doing: stepWords(loading.step),
        })
      : t("Loading card statistics…");
  const elapsed = clockOf(elapsedMs);
  const expected = loading?.expectedMs ?? null;
  let time = t("{elapsed} so far", { elapsed });
  if (expected !== null && elapsedMs < expected) {
    time = t("{elapsed} of about {expected}", { elapsed, expected: clockOf(expected) });
  } else if (expected !== null) {
    time = t("{elapsed} · almost done", { elapsed });
  }
  return `${doing} · ${time}`;
}

/** Whether a failed read is asked again: it found no answer in time (`ApiUnreachableError`) while the server still reports a load. */
export async function askAgain(cause: unknown, ask: () => Promise<StatsLoading> = getStatsLoading): Promise<boolean> {
  if (!(cause instanceof ApiUnreachableError)) return false;
  try {
    return (await ask()).loading;
  } catch {
    return false;
  }
}

type BarView = { share: number; words: string };

/**
 * R5219000: one read's wait, kept by the page across the bar's mounts: when it began (`since`) and the most the
 * bar has drawn (`share`). The page clears it once its read stops waiting.
 */
export type LoadCarry = { since: number; share: number };

/**
 * The progress bar, mounted while the page's read waits. From `STATS_LOADING_AFTER_MS` it redraws every
 * `STATS_LOADING_TICK_MS` on the page's own clock and asks every `STATS_LOADING_POLL_MS` (R3205000: neither while
 * the tab is hidden). A reported load's elapsed time is carried between answers; with none, the page's own wait
 * stands in. The bar never draws less than it drew (R5219000): with a `carryRef`, a bar mounted again while the
 * same read waits is timed from that read's wait and starts from the share drawn; without one, from its own mount.
 */
export function StatsLoadProgress({ carryRef }: { carryRef?: { current: LoadCarry | null } }): ReactElement | null {
  const [view, setView] = useState<BarView | null>(null);

  // R3205000: a hidden tab neither asks nor redraws; showing it asks and draws at once. Not `pollWhileVisible`:
  // the ask and the draw share `heard` and `carry`, and it would go quiet on an idle tab (R4691001), freezing a
  // visible bar. A bare `visibilitychange`, not `pageWake`, whose `online` wake would ask with nobody looking.
  useEffect(() => {
    const controller = new AbortController();
    const carry = carryRef?.current ?? { since: Date.now(), share: 0 };
    if (carryRef !== undefined) carryRef.current = carry;
    let heard: { answer: StatsLoading; at: number } | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let ticker: ReturnType<typeof setInterval> | undefined;
    let started = false;
    // One ask at a time: a wake during an ask must not start a second, or two chains would poll forever.
    let asking = false;
    const ask = async (): Promise<void> => {
      if (asking || controller.signal.aborted) return;
      asking = true;
      try {
        if (document.visibilityState !== "hidden") {
          try {
            const answer = await getStatsLoading(controller.signal);
            if (!controller.signal.aborted) heard = { answer, at: Date.now() };
          } catch {
            // A failed ask leaves the bar on its own clock; the next may answer.
          }
        }
      } finally {
        asking = false;
      }
      if (!controller.signal.aborted) timer = setTimeout(() => void ask(), STATS_LOADING_POLL_MS);
    };
    const draw = (): void => {
      if (document.visibilityState === "hidden") return;
      const now = Date.now();
      const last = heard;
      const answer = last?.answer ?? null;
      const elapsed = last !== null && last.answer.loading ? last.answer.elapsedMs + (now - last.at) : now - carry.since;
      carry.share = Math.max(carry.share, loadShare(elapsed, answer?.expectedMs ?? null));
      setView({ share: carry.share, words: loadWords(answer, elapsed) });
    };
    const begin = (): void => {
      started = true;
      void ask();
      draw();
      ticker = setInterval(draw, STATS_LOADING_TICK_MS);
    };
    timer = setTimeout(
      begin,
      Math.max(0, carry.since + STATS_LOADING_AFTER_MS - Date.now()),
    );
    const onShow = (): void => {
      if (document.visibilityState !== "visible") return;
      // Before the delayed start there is nothing to catch up to: the start still to come shows the bar.
      if (Date.now() < carry.since + STATS_LOADING_AFTER_MS) return;
      clearTimeout(timer);
      if (!started) {
        begin();
        return;
      }
      // Ask and draw at once, starting the pace over so the wake does not bunch with its timer. With an ask in
      // flight the wake's ask is a no-op (`asking`), so still only one chain polls on.
      void ask();
      draw();
    };
    document.addEventListener("visibilitychange", onShow);
    return () => {
      controller.abort();
      clearTimeout(timer);
      clearInterval(ticker);
      document.removeEventListener("visibilitychange", onShow);
    };
  }, [carryRef]);

  if (view === null) return null;
  return (
    <div className="stats-load" role="status">
      <div
        className="stats-load__bar"
        role="progressbar"
        aria-label={t("Loading card statistics…")}
        aria-valuemin={0}
        aria-valuemax={PERCENT}
        aria-valuenow={Math.round(view.share * PERCENT)}
      >
        <div className="stats-load__fill" style={{ width: `${String(view.share * PERCENT)}%` }} />
      </div>
      <p className="stats-load__words">{view.words}</p>
    </div>
  );
}
