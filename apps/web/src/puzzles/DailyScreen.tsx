// The Daily puzzle (#8360, §17.10): a day's three puzzles with the account's marks, the streak, and the past days,
// played for no rating (R8357002). With a tier in the address, that puzzle is on the board.

import { useRef, useState, type ReactElement } from "react";

import { countdownWords, useSecondsUntil } from "../auth/cooldown.ts";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatDay, formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths, puzzlesDailyPath, useSearch, wantedPuzzle } from "../net/navigate.ts";
import { getDailyPuzzles, getPuzzleStanding, type DailyPuzzles, type DailyState, type PlayTier } from "../net/puzzles.ts";
import type { PracticePacing } from "../practice/config.ts";
import type { PracticeHost } from "../practice/host.ts";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { usePolled } from "../together/session.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import { PUZZLE_ARCHIVE_DAYS } from "./config.ts";
import { dayBefore, endOfDay, realDay, utcDay } from "./days.ts";
import { PuzzleScreen } from "./PuzzleScreen.tsx";
import { PuzzlesFrame } from "./PuzzlesFrame.tsx";
import { StreakWords } from "./StreakWords.tsx";
import { puzzleArchiveDayTestid, puzzleDailyMarkTestid, puzzleDailyTestid, puzzleDailyTierTestid } from "./testids.ts";
import { usePuzzleSeat } from "./usePuzzleSeat.ts";
import { goalWords, tierName, tierOf } from "./words.ts";

/** What the server answers for a past day nobody opened (R8357002). */
const NEVER_MADE_STATUS = 404;

type Tiers = DailyPuzzles["puzzles"];

function markWords(state: DailyState): string {
  switch (state) {
    case "solved":
      return t("Solved");
    case "failed":
      return t("Not solved yet");
    case "unattempted":
      return t("Not tried yet");
  }
}

function TierRow({ day, past, tier, puzzle, state, kept }: Tiers[number] & { day: string; past: boolean; kept: boolean }): ReactElement {
  const name = tierName(tier);
  if (puzzle === null) {
    return (
      <li className="puzzle-daily-row" data-testid={puzzleDailyTierTestid(tier)}>
        <div className="puzzle-daily-row__words">
          <strong>{name}</strong>
          <span className="puzzles-dim" data-testid={puzzleDailyMarkTestid(tier, past ? "missing" : "making")}>
            {past ? t("None was made that day.") : t("Still being made. Check back in a little while.")}
          </span>
        </div>
      </li>
    );
  }
  return (
    <li className="puzzle-daily-row" data-testid={puzzleDailyTierTestid(tier)} data-state={state}>
      <div className="puzzle-daily-row__words">
        <strong>{name}</strong>
        <span>{goalWords(puzzle.goal)}</span>
        <span className="puzzles-dim">
          {t("Rated {rating}", { rating: formatNumber(Math.round(puzzle.rating)) })}
          {kept ? (
            <>
              {" · "}
              <span className="puzzle-daily-mark" data-state={state} data-testid={puzzleDailyMarkTestid(tier, state)}>
                {markWords(state)}
              </span>
            </>
          ) : null}
        </span>
      </div>
      <button
        type="button"
        className={state === "solved" ? undefined : "button-primary"}
        aria-label={state === "unattempted" ? t("Play the {tier} puzzle", { tier: name }) : t("Play again: {tier}", { tier: name })}
        onClick={() => {
          navigate(puzzlesDailyPath(past ? day : null, tier));
        }}
      >
        {state === "unattempted" ? t("Play") : t("Play again")}
      </button>
    </li>
  );
}

function NextIn({ day, onNewDay }: { day: string; onNewDay: () => void }): ReactElement {
  const left = useSecondsUntil(endOfDay(day));
  return left === 0 ? (
    <p>
      <button type="button" data-testid={puzzleDailyTestid.newDay} onClick={onNewDay}>
        {t("Show the new day's puzzles")}
      </button>
    </p>
  ) : (
    <p className="puzzles-dim" data-testid={puzzleDailyTestid.nextIn}>
      {t("New puzzles in {time}", { time: countdownWords(left) })}
    </p>
  );
}

/** The days before today, a page at a time. */
function Archive({ today, shown }: { today: string; shown: string }): ReactElement {
  const [page, setPage] = useState(0);
  const first = page * PUZZLE_ARCHIVE_DAYS + 1;
  const days = Array.from({ length: PUZZLE_ARCHIVE_DAYS }, (_, index) => dayBefore(today, first + index));
  return (
    <section className="puzzle-archive" data-testid={puzzleDailyTestid.archive} aria-labelledby="puzzle-archive-title">
      <h2 id="puzzle-archive-title">{t("Past days")}</h2>
      <p className="puzzles-dim">{t("Play any day you missed. Past days don't move your rating or your streak.")}</p>
      <ul className="puzzle-archive__days">
        {days.map((day) => (
          <li key={day}>
            <a
              href={puzzlesDailyPath(day)}
              aria-current={day === shown ? "page" : undefined}
              data-testid={puzzleArchiveDayTestid(day)}
              onClick={followInApp(puzzlesDailyPath(day))}
            >
              {formatDay(day)}
            </a>
          </li>
        ))}
      </ul>
      <div className="row">
        <button type="button" data-testid={puzzleDailyTestid.newer} disabled={page === 0} onClick={() => { setPage(page - 1); }}>
          {t("Newer days")}
        </button>
        <button type="button" data-testid={puzzleDailyTestid.older} onClick={() => { setPage(page + 1); }}>
          {t("Older days")}
        </button>
      </div>
    </section>
  );
}

/** The next of the day's puzzles there is to solve, after `tier` in the day's order. */
function nextUnsolved(puzzles: Tiers, tier: PlayTier): PlayTier | null {
  return puzzles.find((entry) => entry.tier !== tier && entry.puzzle !== null && entry.state !== "solved")?.tier ?? null;
}

type DayProps = DailyScreenProps & {
  /** The day asked for; null for today's by the server's clock. */
  asked: string | null;
  tier: PlayTier | null;
  signedIn: boolean;
};

/** One day, its puzzles and the account's marks read together. */
function Day({ asked, tier, signedIn, hostFactory, pacing }: DayProps): ReactElement {
  // Read again by the day first served, so a turn submitted as midnight passes keeps its puzzle on the board.
  const served = useRef(asked);
  const [read, reload] = usePolled(
    () =>
      Promise.all([
        getDailyPuzzles(served.current, signedIn).then((answer) => {
          served.current = answer.day;
          return answer;
        }),
        // The streak is an extra: a day still plays without it.
        signedIn && asked === null ? getPuzzleStanding().catch(() => null) : Promise.resolve(null),
      ]),
    null,
  );
  const [openedOn] = useState(() => utcDay(Date.now()));
  const today = asked === null && read.kind === "ready" ? read.value[0].day : openedOn;
  const day = asked ?? today;
  const past = asked !== null && asked !== today;

  const opened: { puzzle: Puzzle; state: DailyState } | null =
    read.kind === "ready" && tier !== null
      ? (read.value[0].puzzles.flatMap((entry) =>
          entry.tier === tier && entry.puzzle !== null ? [{ puzzle: entry.puzzle, state: entry.state }] : [],
        )[0] ?? null)
      : null;
  if (read.kind === "ready" && tier !== null && opened !== null) {
    const after = nextUnsolved(read.value[0].puzzles, tier);
    return (
      <PuzzleScreen
        key={opened.puzzle.id}
        puzzle={opened.puzzle}
        mode="daily"
        heading={t("Daily puzzle: {tier}", { tier: tierName(tier) })}
        signedIn={signedIn}
        attempted={opened.state !== "unattempted"}
        unrated={past ? t("A past Daily puzzle doesn't move your rating.") : undefined}
        back={puzzlesDailyPath(asked)}
        next={
          after === null
            ? undefined
            : {
                label: t("Play the {tier} puzzle", { tier: tierName(after) }),
                onNext: () => {
                  navigate(puzzlesDailyPath(asked, after));
                },
              }
        }
        onAttempt={reload}
        hostFactory={hostFactory}
        pacing={pacing}
      />
    );
  }

  return (
    <PuzzlesFrame title={t("Daily puzzle")} back={paths.puzzles} testId={puzzleDailyTestid.screen}>
      <h2 data-testid={puzzleDailyTestid.day}>{past ? formatDay(day) : t("Today, {day}", { day: formatDay(day) })}</h2>
      {past ? (
        <p>
          <a href={puzzlesDailyPath(null)} data-testid={puzzleDailyTestid.today} onClick={followInApp(puzzlesDailyPath(null))}>
            {t("Go to today's puzzles")}
          </a>
        </p>
      ) : (
        <NextIn
          day={day}
          onNewDay={() => {
            served.current = null;
            reload();
          }}
        />
      )}
      {read.kind === "loading" ? (
        <Skeleton variant="rows" label={t("Loading the day's puzzles…")} />
      ) : read.kind === "failed" ? (
        read.status === NEVER_MADE_STATUS ? (
          <EmptyState
            text={t("Nobody played that day, so it has no puzzles.")}
            testId={puzzleDailyTestid.none}
            action={{ label: t("Go to today's puzzles"), to: puzzlesDailyPath(null) }}
          />
        ) : (
          <LoadFailed what={t("The day's puzzles didn't load.")} failure={read} onRetry={reload} />
        )
      ) : (
        <>
          {read.value[1] === null ? null : <StreakWords streak={read.value[1].streak} testId={puzzleDailyTestid.streak} />}
          <ul className="puzzle-daily-rows">
            {read.value[0].puzzles.map((entry) => (
              <TierRow key={entry.tier} {...entry} day={day} past={past} kept={signedIn} />
            ))}
          </ul>
          {signedIn ? null : (
            <p>
              <a href={paths.login} onClick={followInApp(paths.login)}>
                {t("Sign in to keep your marks and a streak")}
              </a>
            </p>
          )}
        </>
      )}
      <Archive today={today} shown={day} />
    </PuzzlesFrame>
  );
}

export type DailyScreenProps = { hostFactory?: () => PracticeHost; pacing?: PracticePacing };

export function DailyScreen({ hostFactory, pacing }: DailyScreenProps): ReactElement {
  useLocale();
  const wanted = wantedPuzzle(useSearch());
  const asked = realDay(wanted.day);
  const seat = usePuzzleSeat();
  if (seat.kind === "loading" || seat.kind === "failed") {
    return (
      <PuzzlesFrame title={t("Daily puzzle")} back={paths.puzzles} testId={puzzleDailyTestid.screen}>
        {seat.kind === "failed" ? (
          <LoadFailed what={t("Your account didn't load.")} failure={seat.failure} onRetry={seat.retry} />
        ) : (
          <Skeleton variant="rows" label={t("Loading the day's puzzles…")} />
        )}
      </PuzzlesFrame>
    );
  }
  return (
    <Day
      // Another day, or another caller, is another read.
      key={`${asked ?? "today"} ${seat.kind}`}
      asked={asked}
      tier={tierOf(wanted.tier)}
      signedIn={seat.kind === "player"}
      hostFactory={hostFactory}
      pacing={pacing}
    />
  );
}
