// Infinite (#8360, §17.8): one puzzle after another in the tier the address names. The server picks each; asking
// again before an attempt serves the same one, so leaving and coming back loses nothing but the turn's moves.

import { useEffect, useState, type ReactElement } from "react";

import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { ApiRequestError } from "../net/api.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { navigate, puzzlesInfinitePath, puzzlesPath, useSearch, wantedPuzzle } from "../net/navigate.ts";
import { getNextPuzzle, type NextPuzzle, type PlayTier } from "../net/puzzles.ts";
import type { PracticePacing } from "../practice/config.ts";
import type { PracticeHost } from "../practice/host.ts";
import { PuzzleStage } from "./PuzzleBoard.tsx";
import { PuzzlesFrame } from "./PuzzlesFrame.tsx";
import { PuzzleScreen } from "./PuzzleScreen.tsx";
import { puzzleTestid } from "./testids.ts";
import { TierPicker } from "./TierPicker.tsx";
import { usePuzzleSeat } from "./usePuzzleSeat.ts";
import { DEFAULT_TIER, tierName, tierOf } from "./words.ts";

/** What the server answers with no puzzle ready in the tier (R8356000). */
const NONE_READY_STATUS = 503;

type Served =
  | { kind: "loading" }
  | { kind: "ready"; next: NextPuzzle; round: number }
  | { kind: "none" }
  | { kind: "failed"; failure: ReadFailure };

/** The puzzle being played, asked for again at each `round`. */
function useServed(tier: PlayTier, signedIn: boolean | null, round: number): Served {
  const key = `${tier} ${String(signedIn)} ${String(round)}`;
  const [answer, setAnswer] = useState<{ key: string; served: Served } | null>(null);
  useEffect(() => {
    if (signedIn === null) return;
    const abort = new AbortController();
    const settle = (served: Served): void => {
      if (!abort.signal.aborted) setAnswer({ key, served });
    };
    getNextPuzzle(tier, signedIn, abort.signal).then(
      (next) => {
        settle({ kind: "ready", next, round });
      },
      (cause: unknown) => {
        const none = cause instanceof ApiRequestError && cause.status === NONE_READY_STATUS;
        settle(none ? { kind: "none" } : { kind: "failed", failure: readFailureOf(cause) });
      },
    );
    return () => {
      abort.abort();
    };
  }, [tier, signedIn, round, key]);
  return answer !== null && answer.key === key ? answer.served : { kind: "loading" };
}

export type InfiniteScreenProps = { hostFactory?: () => PracticeHost; pacing?: PracticePacing };

export function InfiniteScreen({ hostFactory, pacing }: InfiniteScreenProps): ReactElement {
  useLocale();
  const tier = tierOf(wantedPuzzle(useSearch()).tier) ?? DEFAULT_TIER;
  const seat = usePuzzleSeat();
  const [round, setRound] = useState(0);
  const signedIn = seat.kind === "player" ? true : seat.kind === "guest" ? false : null;
  const served = useServed(tier, signedIn, round);
  const again = (): void => {
    setRound((count) => count + 1);
  };
  const back = puzzlesPath(tier);

  if (seat.kind === "failed" || served.kind === "failed" || served.kind === "none") {
    return (
      <PuzzlesFrame title={t("Infinite puzzles")} back={back}>
        <TierPicker
          value={tier}
          onChange={(picked) => {
            navigate(puzzlesInfinitePath(picked), { replace: true });
          }}
        />
        {seat.kind === "failed" ? (
          <LoadFailed what={t("Your account didn't load.")} failure={seat.failure} onRetry={seat.retry} testId={puzzleTestid.failed} retryTestId={puzzleTestid.retry} />
        ) : served.kind === "failed" ? (
          <LoadFailed what={t("The puzzle didn't load.")} failure={served.failure} onRetry={again} testId={puzzleTestid.failed} retryTestId={puzzleTestid.retry} />
        ) : (
          <EmptyState
            text={t("No {tier} puzzle is ready just now. Try another difficulty, or check back soon.", { tier: tierName(tier) })}
            testId={puzzleTestid.none}
            action={{ label: t("Try again"), onPress: again, testId: puzzleTestid.retry }}
          />
        )}
      </PuzzlesFrame>
    );
  }
  if (served.kind === "loading" || signedIn === null) {
    return (
      <PuzzleStage>
        <p className="practice-stage__status" data-testid={puzzleTestid.loading} role="status">
          {t("Finding a puzzle…")}
        </p>
      </PuzzleStage>
    );
  }
  return (
    <PuzzleScreen
      // A guest can be served the same puzzle twice running.
      key={`${served.next.puzzle.id} ${String(served.round)}`}
      puzzle={served.next.puzzle}
      mode="infinite"
      heading={t("{tier} puzzle", { tier: tierName(tier) })}
      signedIn={signedIn}
      back={back}
      next={{ label: t("Next puzzle"), onNext: again }}
      hostFactory={hostFactory}
      pacing={pacing}
    />
  );
}
