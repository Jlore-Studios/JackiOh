// The Puzzles hub (#8360, R8360002): the player's rating and streak, the difficulty, and the ways to play. Puzzle Rush,
// the Puzzle Hall of Fame and the Leaderboards stand here as what is coming until parts 10, 15 and 11 of #8351 open them.

import type { ReactElement, ReactNode } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths, puzzlesDailyPath, puzzlesInfinitePath, puzzlesPath, useSearch, wantedPuzzle } from "../net/navigate.ts";
import { getDailyPuzzles, getPuzzleStanding, type DailyPuzzles, type PlayTier } from "../net/puzzles.ts";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { usePolled } from "../together/session.ts";
import { PuzzlesFrame } from "./PuzzlesFrame.tsx";
import { StreakWords } from "./StreakWords.tsx";
import { puzzlesTestid } from "./testids.ts";
import { TierPicker } from "./TierPicker.tsx";
import { usePuzzleSeat } from "./usePuzzleSeat.ts";
import { DEFAULT_TIER, tierName, tierOf } from "./words.ts";

/** The account's puzzle rating and streak; the rating is shown as a number, unlike the ladder's (R8356002). */
function Standing(): ReactElement {
  const [standing, retry] = usePolled(getPuzzleStanding, null);
  if (standing.kind === "failed") {
    return (
      <LoadFailed compact what={t("Your puzzle rating didn't load.")} failure={standing} onRetry={retry} testId={puzzlesTestid.ratingFailed} />
    );
  }
  if (standing.kind === "loading") return <Skeleton variant="control" label={t("Loading your puzzle rating…")} />;
  const { rating, streak } = standing.value;
  return (
    <div className="puzzles-standing">
      <p className="puzzles-rating">
        <span className="puzzles-dim">{t("Your puzzle rating")}</span>
        <strong data-testid={puzzlesTestid.rating}>{formatNumber(rating)}</strong>
      </p>
      <StreakWords streak={streak} testId={puzzlesTestid.streak} />
    </div>
  );
}

function dailyWords(daily: DailyPuzzles): string {
  const ready = daily.puzzles.filter(({ puzzle }) => puzzle !== null);
  const solved = ready.filter(({ state }) => state === "solved").length;
  const count = ready.length;
  if (count === 0) return t("Today's are still being made");
  if (solved === count) return t("Today's are all solved");
  return t("Today: {solved} of {count} solved", { solved: formatNumber(solved), count: formatNumber(count) });
}

/** Today's Daily puzzle for an account. A guest's read would spend one of the hour's puzzles (R8356004) to say nothing. */
function DailyToday(): ReactElement | null {
  const [daily] = usePolled(() => getDailyPuzzles(null, true), null);
  if (daily.kind !== "ready") return null;
  return (
    <span className="puzzles-card__state" data-testid={puzzlesTestid.dailyState}>
      {dailyWords(daily.value)}
    </span>
  );
}

type ModeCard = { name: string; line: string; testId: string; children?: ReactNode };

function LinkCard({ name, line, testId, href, children }: ModeCard & { href: string }): ReactElement {
  return (
    <a className="puzzles-card" href={href} data-testid={testId} onClick={followInApp(href)}>
      <span className="puzzles-card__name">{name}</span>
      <span className="puzzles-card__line">{line}</span>
      {children}
    </a>
  );
}

/** A mode a later part opens: named, and nothing to press. */
function ComingCard({ name, line, testId }: ModeCard): ReactElement {
  return (
    <div className="puzzles-card puzzles-card--coming" data-testid={testId}>
      <span className="puzzles-card__name">{name}</span>
      <span className="puzzles-card__line">{line}</span>
      <span className="puzzles-card__state">{t("Coming soon")}</span>
    </div>
  );
}

export function HubScreen(): ReactElement {
  useLocale();
  const tier = tierOf(wantedPuzzle(useSearch()).tier) ?? DEFAULT_TIER;
  const seat = usePuzzleSeat();
  const pick = (picked: PlayTier): void => {
    // Kept in the address, so Back from a puzzle finds it again.
    navigate(puzzlesPath(picked), { replace: true });
  };
  return (
    <PuzzlesFrame title={t("Puzzles")} back={paths.play} testId={puzzlesTestid.hub}>
      <p>{t("One board, one turn, one goal. Can you find the line?")}</p>
      {seat.kind === "loading" ? (
        <Skeleton variant="control" label={t("Loading your puzzle rating…")} />
      ) : seat.kind === "failed" ? (
        <LoadFailed compact what={t("Your puzzle rating didn't load.")} failure={seat.failure} onRetry={seat.retry} testId={puzzlesTestid.ratingFailed} />
      ) : seat.kind === "player" ? (
        <Standing />
      ) : (
        <p data-testid={puzzlesTestid.signIn}>
          <a href={paths.login} onClick={followInApp(paths.login)}>
            {t("Sign in to keep a rating")}
          </a>
        </p>
      )}
      <TierPicker value={tier} onChange={pick} />
      <ul className="puzzles-cards">
        <li>
          <LinkCard
            name={t("Infinite")}
            line={t("One {tier} puzzle after another, picked for your rating.", { tier: tierName(tier) })}
            testId={puzzlesTestid.infinite}
            href={puzzlesInfinitePath(tier)}
          />
        </li>
        <li>
          <ComingCard name={t("Puzzle Rush")} line={t("As many as you can against the clock.")} testId={puzzlesTestid.rush} />
        </li>
        <li>
          <LinkCard
            name={t("Daily puzzle")}
            line={t("Three new puzzles a day, the same for everyone.")}
            testId={puzzlesTestid.daily}
            href={puzzlesDailyPath(null)}
          >
            {seat.kind === "player" ? <DailyToday /> : null}
          </LinkCard>
        </li>
      </ul>
      <ul className="puzzles-cards puzzles-cards--more">
        <li>
          <ComingCard name={t("Puzzle Hall of Fame")} line={t("The hardest puzzles, and who solved them.")} testId={puzzlesTestid.hallOfFame} />
        </li>
        <li>
          <ComingCard name={t("Leaderboards")} line={t("The best puzzle solvers.")} testId={puzzlesTestid.leaderboards} />
        </li>
      </ul>
    </PuzzlesFrame>
  );
}
