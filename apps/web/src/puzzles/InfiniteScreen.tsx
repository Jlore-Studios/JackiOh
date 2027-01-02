// `/puzzles/infinite?tier=` (#8360, §17.8): one puzzle after another of a tier, each first try rated for an account. Of
// either game, which its source reads and plays (R9974001).

import { useCallback, useState, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths, puzzlesPath } from "../net/navigate.ts";
import type { Puzzler, RatingMove } from "../net/puzzles.ts";
import type { PracticeHost } from "../practice/host.ts";
import { BackLink } from "../routes/nav.tsx";
import type { PickedTier } from "./config.ts";
import { puzzlePath, type PlayedPuzzle, type PuzzleSource } from "./sources.ts";
import { puzzlesTestid } from "./testids.ts";
import { TierPicker } from "./TierPicker.tsx";
import { useRead } from "./useRead.ts";
import { tierName } from "./words.ts";

/** The server's answer when no puzzle of the tier is ready (R8356000). */
const NONE_READY = 503;

type InfiniteScreenProps<P extends PlayedPuzzle, A extends { rating: RatingMove | null }> = {
  source: PuzzleSource<P, A>;
  who: Puzzler;
  tier: PickedTier;
  hostFactory?: () => PracticeHost;
};

export function InfiniteScreen<P extends PlayedPuzzle, A extends { rating: RatingMove | null }>({ source, who, tier, hostFactory }: InfiniteScreenProps<P, A>): ReactElement {
  useLocale();
  // Not kept over a failed read: Next waits on it.
  const read = useRead(`${who} ${tier}`, () => source.next(who, tier), false);
  const [rating, setRating] = useState<number | null>(null);
  const onAnswered = useCallback((answer: A): void => {
    if (answer.rating !== null) setRating(answer.rating.after);
  }, []);
  if (read.kind === "ready") {
    return (
      <source.Screen
        puzzle={read.value.puzzle}
        round={read.round}
        who={who}
        mode="infinite"
        ratedMode
        heading={source.titled(t("{tier} puzzle", { tier: tierName(tier) }))}
        ownRating={who === "guest" ? null : (rating ?? read.value.rating)}
        next={{ label: t("Next puzzle"), onClick: read.again, busy: read.busy }}
        onLeave={() => navigate(puzzlesPath(source.game))}
        onAnswered={onAnswered}
        hostFactory={hostFactory}
      />
    );
  }
  return (
    <div className="app-shell tavern puzzles-screen one-screen">
      <BackLink to={puzzlesPath(source.game)} title={source.titled(t("Infinite puzzles"))} />
      <section className="panel puzzles-panel one-screen__frame">
        <div className="one-screen__body one-screen__stack">
          <TierPicker tier={tier} onPick={(picked) => navigate(puzzlePath(paths.puzzlesInfinite, source.game, { tier: picked }), { replace: true })} />
          {read.kind === "loading" ? (
            <p role="status" data-testid={puzzlesTestid.loading}>
              {t("Finding a puzzle…")}
            </p>
          ) : read.failure.status === NONE_READY ? (
            <div className="puzzles-none" data-testid={puzzlesTestid.noPuzzle} role="status">
              <p>{t("No puzzle of this difficulty is ready right now. Pick another one, or try again in a moment.")}</p>
              <button type="button" className="button-primary" data-testid={puzzlesTestid.retry} onClick={read.retry}>
                {t("Try again")}
              </button>
            </div>
          ) : (
            <LoadFailed what={t("The puzzle didn't load.")} failure={read.failure} onRetry={read.retry} retryTestId={puzzlesTestid.retry} />
          )}
        </div>
      </section>
    </div>
  );
}
