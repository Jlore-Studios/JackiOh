// `/puzzles/daily[?day=&tier=]` (#8360, §17.10): the day's three puzzles with their marks, the streak, and past days
// from the archive, unrated (R8357002). The day, the marks and what counts are the server's (rule 7).

import { useCallback, useEffect, useState, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatDay, formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { getDailyPuzzles, getOwnPuzzles, type DailyPuzzleState, type DailyPuzzles, type Puzzler } from "../net/puzzles.ts";
import type { PracticeHost } from "../practice/host.ts";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import { PICKED_TIERS, PUZZLE_ARCHIVE_DAYS, PUZZLE_DAILY_REREADS, PUZZLE_DAILY_REREAD_MS } from "./config.ts";
import { heldLine, OWN_STAND_IN } from "./held.ts";
import { PuzzleScreen } from "./PuzzleScreen.tsx";
import { puzzlesTestid } from "./testids.ts";
import { useRead } from "./useRead.ts";
import { streakLine, tierName } from "./words.ts";

const NOT_FOUND = 404;

function dailyPath(day: string | null, tier: string | null): string {
  const query = new URLSearchParams();
  if (day !== null) query.set("day", day);
  if (tier !== null) query.set("tier", tier);
  const search = query.toString();
  return search === "" ? paths.puzzlesDaily : `${paths.puzzlesDaily}?${search}`;
}

/** The `count` UTC days before `day` (`YYYY-MM-DD`), newest first. */
export function daysBefore(day: string, count: number): string[] {
  const start = new Date(`${day}T00:00:00Z`);
  if (Number.isNaN(start.getTime())) return [];
  return Array.from({ length: count }, (_unused, index) => {
    const past = new Date(start);
    past.setUTCDate(past.getUTCDate() - index - 1);
    return past.toISOString().slice(0, day.length);
  });
}

function stateLine(state: DailyPuzzleState): string {
  switch (state) {
    case "solved":
      return t("Solved");
    case "failed":
      return t("Not solved yet");
    case "unattempted":
      return t("Not tried yet");
  }
}

export function DailyScreen({ who, search, hostFactory }: { who: Puzzler; search: string; hostFactory?: () => PracticeHost }): ReactElement {
  useLocale();
  const query = new URLSearchParams(search);
  const day = query.get("day");
  const wanted = PICKED_TIERS.find((tier) => tier === query.get("tier")) ?? null;
  const read = useRead<DailyPuzzles>(`${who} ${day ?? "today"}`, () => getDailyPuzzles(who, day));
  const own = useRead(who === "account" ? "own" : null, getOwnPuzzles);
  // Kept while it is played: a re-read behind the board must not change it. Keyed by the address, since a re-read of
  // today's after midnight UTC answers another day (R9032000).
  const [held, setHeld] = useState<{ day: string | null; puzzle: Puzzle } | null>(null);
  // The newest day the server called today, which the archive counts back from.
  const [today, setToday] = useState<string | null>(null);
  if (day === null && read.kind === "ready" && today !== read.value.day) setToday(read.value.day);

  // R8357000: a puzzle still being made is asked for again.
  const making = read.kind === "ready" && read.value.puzzles.some((slot) => slot.puzzle === null);
  const { again, round, busy } = read;
  const [first, setFirst] = useState({ key: day, round });
  if (first.key !== day) setFirst({ key: day, round });
  const waits = making && !busy && round - first.round < PUZZLE_DAILY_REREADS;
  useEffect(() => {
    if (!waits) return undefined;
    const timer = setTimeout(again, PUZZLE_DAILY_REREAD_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [waits, again, round]);

  const slot = read.kind === "ready" && wanted !== null ? (read.value.puzzles.find((each) => each.tier === wanted) ?? null) : null;
  const playing = wanted === null || read.kind !== "ready" ? null : held !== null && held.day === day && held.puzzle.tier === wanted ? held.puzzle : (slot?.puzzle ?? null);
  if (playing !== null && held?.puzzle !== playing) setHeld({ day, puzzle: playing });
  // Left by Leave or by the browser's Back: the tier opens next on the puzzle the server holds then (R8357000).
  if (wanted === null && held !== null) setHeld(null);
  const past = day !== null && day !== today;
  // R9032000: an answered try moved the marks and may have moved the streak, however the board is left.
  const { again: ownAgain } = own;
  const onAnswered = useCallback((): void => {
    again();
    ownAgain();
  }, [again, ownAgain]);

  if (playing !== null) {
    const leave = (): void => {
      navigate(dailyPath(day, null));
      again();
      ownAgain();
    };
    // R9713000: the first later tier ready and not tried, in what the read holds now; never an earlier one.
    const slots = read.kind === "ready" ? read.value.puzzles : [];
    const onward = PICKED_TIERS.slice(PICKED_TIERS.findIndex((tier) => tier === wanted) + 1).find((tier) =>
      slots.some((each) => each.tier === tier && each.puzzle !== null && each.state === "unattempted"),
    );
    return (
      <PuzzleScreen
        puzzle={playing}
        who={who}
        mode="daily"
        ratedMode={!past}
        heading={t("Daily puzzle: {tier}", { tier: tierName(playing.tier) })}
        ownRating={own.kind === "ready" ? own.value.rating : null}
        next={
          onward === undefined
            ? { label: t("Back to the day's puzzles"), onClick: leave }
            : { label: t("Next puzzle"), onClick: () => navigate(dailyPath(day, onward), { replace: true }) }
        }
        onLeave={leave}
        onAnswered={who === "account" ? onAnswered : undefined}
        hostFactory={hostFactory}
      />
    );
  }

  const heading = read.kind === "ready" ? formatDay(read.value.day) : day === null ? t("Today") : formatDay(day);
  return (
    <div className="app-shell tavern puzzles-screen one-screen" data-testid={puzzlesTestid.dailyScreen}>
      <BackLink to={paths.puzzles} title={t("Daily puzzle")} />
      <div className="one-screen__body one-screen__stack">
        <section className="panel puzzles-panel">
          <h2>{heading}</h2>
          <p>{past ? t("Past puzzles stay open to play, but move no rating and no streak.") : t("Three new puzzles a day, the same for everyone.")}</p>
          {who === "account" ? (
            <p data-testid={own.kind === "ready" ? puzzlesTestid.dailyStreak : undefined} {...heldLine(own.kind !== "ready")}>
              {streakLine((own.kind === "ready" ? own.value : OWN_STAND_IN).streak)}
            </p>
          ) : null}
          {read.kind === "loading" ? (
            <Skeleton variant="rows" label={t("Loading the day's puzzles…")} testId={puzzlesTestid.loading} />
          ) : read.kind === "failed" && read.failure.status === NOT_FOUND ? (
            <p role="status" data-testid={puzzlesTestid.dailyNone}>
              {t("No Daily puzzle was made that day, so there is none to play.")}
            </p>
          ) : read.kind === "failed" ? (
            <LoadFailed what={t("The day's puzzles didn't load.")} failure={read.failure} onRetry={read.retry} retryTestId={puzzlesTestid.retry} />
          ) : (
            <ul className="puzzles-cards">
              {read.value.puzzles.map(({ tier, puzzle, state }) => (
                <li key={tier}>
                  <button
                    type="button"
                    className="puzzles-card"
                    data-testid={puzzlesTestid.dailyTier(tier)}
                    data-state={state}
                    disabled={puzzle === null}
                    onClick={() => navigate(dailyPath(day, tier))}
                  >
                    <span className="puzzles-card__name">{tierName(tier)}</span>
                    <span className="puzzles-card__line">
                      {puzzle === null
                        ? waits || busy
                          ? t("Still being made…")
                          : t("Not ready yet. Come back later.")
                        : who === "guest"
                          ? t("Rating {rating}", { rating: formatNumber(puzzle.rating) })
                          : `${stateLine(state)} · ${t("Rating {rating}", { rating: formatNumber(puzzle.rating) })}`}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
        <section className="panel puzzles-panel" aria-label={t("Past days")}>
          <h2>{t("Past days")}</h2>
          <div className="puzzles-days">
            {day === null ? null : (
              <button type="button" className="button-secondary" data-testid={puzzlesTestid.dailyToday} onClick={() => navigate(dailyPath(null, null))}>
                {t("Today")}
              </button>
            )}
            {daysBefore(today ?? new Date().toISOString().slice(0, "YYYY-MM-DD".length), PUZZLE_ARCHIVE_DAYS).map((each) => (
              <button
                key={each}
                type="button"
                className="button-secondary button-toggle"
                aria-pressed={each === day}
                data-testid={puzzlesTestid.dailyPast(each)}
                onClick={() => navigate(dailyPath(each, null))}
              >
                {formatDay(each)}
              </button>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
