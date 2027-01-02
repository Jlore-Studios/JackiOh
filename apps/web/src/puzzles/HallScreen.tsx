// `/puzzles/hall-of-fame[?game=&puzzle=]` (#8366, §17.15): the Puzzle Hall of Fame's puzzles in order, open from the
// start, the two card backs its solves earn and how far along the player is. What is solved and what was granted are the
// server's (rule 7). Of either game, which its source reads and plays (R9975002); Battlegrounds' earns no card back.

import { useState, type ReactElement } from "react";

import { CardBack } from "../cards/CardBack.tsx";
import FillBar from "../economy/FillBar.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t, together, useLocale } from "../i18n/i18n.ts";
import { navigate, paths, puzzlesPath } from "../net/navigate.ts";
import type { PuzzleHall, Puzzler, RatingMove } from "../net/puzzles.ts";
import type { PracticeHost } from "../practice/host.ts";
import { Plaque } from "../plaque/Plaque.tsx";
import { BackLink } from "../routes/nav.tsx";
import { useKeptScroll } from "../shell/useKeptScroll.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { SignInFirst } from "./SignInFirst.tsx";
import { puzzlePath, type ListedHall, type PlayedPuzzle, type PuzzleSource } from "./sources.ts";
import { puzzlesTestid } from "./testids.ts";
import { useRead } from "./useRead.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";

/** R8366003: the card backs just granted, each drawn. */
export function EarnedBacks({ ids }: { ids: readonly string[] }): ReactElement | null {
  if (ids.length === 0) return null;
  return (
    <div className="puzzle-earned" role="status" data-testid={puzzlesTestid.hallEarned}>
      {ids.map((id) => (
        <p key={id} className="puzzle-earned__back">
          <span className="puzzle-back">
            <CardBack back={id} />
          </span>
          {t("You earned the {name} card back. Put it on in your collection.", { name: cosmeticName(id) })}
        </p>
      ))}
    </div>
  );
}

function Reward({ reward, solved }: { reward: PuzzleHall["rewards"][number]; solved: number }): ReactElement {
  const earned = solved >= reward.at;
  return (
    <li className="puzzle-reward" data-testid={puzzlesTestid.hallReward(reward.cosmeticId)} data-earned={earned ? "true" : "false"}>
      <span className="puzzle-back">
        <CardBack back={reward.cosmeticId} />
      </span>
      <span className="puzzle-reward__words">
        <span className="puzzle-reward__name">{cosmeticName(reward.cosmeticId)}</span>
        <FillBar
          label={earned ? t("Earned") : t("Solve {count} to earn it", { count: formatNumber(reward.at) })}
          size={reward.at}
          value={Math.min(solved, reward.at)}
        />
      </span>
    </li>
  );
}

type HallScreenProps<P extends PlayedPuzzle, A extends { rating: RatingMove | null }> = {
  source: PuzzleSource<P, A>;
  who: Puzzler;
  search: string;
  hostFactory?: () => PracticeHost;
};

export function HallScreen<P extends PlayedPuzzle, A extends { rating: RatingMove | null }>({ source, who, search, hostFactory }: HallScreenProps<P, A>): ReactElement {
  useLocale();
  const hallPath = (puzzle: string | null): string => puzzlePath(paths.puzzlesHall, source.game, { puzzle });
  const cards = source.game === "cards";
  const wanted = new URLSearchParams(search).get("puzzle");
  const read = useRead<ListedHall<P>>(`hall ${who}`, () => source.hall(who));
  // Told by the read that granted them, which the next one no longer says.
  const [granted, setGranted] = useState<readonly string[]>([]);
  if (read.kind === "ready" && read.value.granted.some((id) => !granted.includes(id))) {
    setGranted([...new Set([...granted, ...read.value.granted])]);
  }
  const entry = read.kind === "ready" ? read.value.puzzles.find((each) => each.puzzle.id === wanted) : undefined;
  // R768000: the list comes back where it was left. Kept on the puzzle drawn, not on the address: while the read
  // is out the list still shows.
  const { box, remember } = useKeptScroll(entry !== undefined);
  if (entry !== undefined) {
    const leave = (): void => {
      navigate(hallPath(null));
      read.again();
    };
    // R9713000: the first puzzle after this one, in the list's order, not solved yet; never an earlier one.
    const puzzles = read.kind === "ready" ? read.value.puzzles : [];
    const onward = puzzles.slice(puzzles.indexOf(entry) + 1).find((each) => !each.solved);
    // No key: the next puzzle starts on this one's board and engine.
    return (
      <source.Screen
        puzzle={entry.puzzle}
        who={who}
        mode="hall"
        ratedMode={false}
        heading={t(entry.title)}
        hint={entry.hint === undefined ? undefined : t(entry.hint)}
        ownRating={null}
        solvedBefore={entry.solved}
        earned={(answer: A) => <EarnedBacks ids={source.granted(answer)} />}
        next={
          onward === undefined
            ? { label: t("Back to the hall of fame"), onClick: leave }
            : { label: t("Next puzzle"), onClick: () => navigate(hallPath(onward.puzzle.id), { replace: true }) }
        }
        onLeave={leave}
        // R9100000: an answered try may have moved the marks, however the board is left.
        onAnswered={who === "account" ? read.again : undefined}
        hostFactory={hostFactory}
      />
    );
  }
  return (
    <div className="app-shell tavern puzzles-screen one-screen" data-testid={puzzlesTestid.hallScreen}>
      <BackLink to={puzzlesPath(source.game)} title={source.titled(t("Puzzle hall of fame"))} />
      <section className="panel puzzles-panel one-screen__frame">
        <div className="one-screen__body one-screen__stack" ref={box}>
          <p>{cards ? t("Unrated, and each has one answer.") : t("Unrated, and each turns on one idea.")}</p>
          {read.kind === "loading" ? (
            <Skeleton variant="rows" label={t("Loading the hall of fame…")} testId={puzzlesTestid.loading} />
          ) : read.kind === "failed" ? (
            <LoadFailed what={t("The hall of fame didn't load.")} failure={read.failure} onRetry={read.retry} retryTestId={puzzlesTestid.retry} />
          ) : (
            <>
              {who === "guest" ? (
                <SignInFirst why={together(cards ? "Your solves are kept, and earn card backs, once you have an account." : "{signIn} to keep your solves.", "Sign in")} />
              ) : (
                <p className="puzzle-boards__own" data-testid={puzzlesTestid.hallSolved}>
                  {t("Solved: {solved} of {total}", { solved: formatNumber(read.value.solved), total: formatNumber(read.value.puzzles.length) })}
                </p>
              )}
              <EarnedBacks ids={granted} />
              {read.value.rewards.length === 0 ? null : (
                <ul className="puzzles-cards" aria-label={t("Card backs to earn")}>
                  {read.value.rewards.map((reward) => (
                    <Reward key={reward.cosmeticId} reward={reward} solved={read.value.solved} />
                  ))}
                </ul>
              )}
              <ol className="puzzles-cards" aria-label={t("Puzzles")}>
                {read.value.puzzles.map(({ title, puzzle, solved }, index) => (
                  <li key={puzzle.id}>
                    <Plaque
                      name={`${formatNumber(index + 1)}. ${t(title)}`}
                      className="puzzles-card"
                      data-testid={puzzlesTestid.hallPuzzle(puzzle.id)}
                      data-state={solved ? "solved" : "unsolved"}
                      onClick={() => {
                      remember();
                      navigate(hallPath(puzzle.id));
                    }}
                    >
                      <span className="plaque__line">
                        {solved
                          ? `${t("Solved")} · ${t("Rating {rating}", { rating: formatNumber(puzzle.rating) })}`
                          : t("Rating {rating}", { rating: formatNumber(puzzle.rating) })}
                      </span>
                    </Plaque>
                  </li>
                ))}
              </ol>
            </>
          )}
        </div>
      </section>
    </div>
  );
}
