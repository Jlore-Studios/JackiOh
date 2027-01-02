// A Battlegrounds puzzle on the mode's own screens (R9974000): its tavern with the goal, the enemy and the next Refresh
// in place of the standings and the clock, then the fight the server's verdict names, and the result once that is seen.
// A chunk of its own, drawn through `LazyBgPuzzleBoard` (R9337000).

import { useEffect, useMemo, useState, useSyncExternalStore, type ReactElement, type ReactNode } from "react";

import type { BgAction } from "@jackioh/run";

import BattlegroundsScreen from "../battlegrounds/BattlegroundsScreen.tsx";
import { BattlegroundsContext, PuzzleTableContext, WayOutContext, type PuzzleTable } from "../battlegrounds/store.ts";
import { useMarkBoardShown } from "../game/boardShown.ts";
import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import type { BgAttemptAnswer, BgPuzzleShown } from "../net/battlegroundsPuzzles.ts";
import { claimUpdateReload, reloadPage } from "../net/update.ts";
import { carriesBgPuzzle, createBgPuzzleStore, type BgPuzzleStore, type Playback } from "./bgPuzzleStore.ts";
import { BgGoalPlacard } from "./GoalPlacard.tsx";
import { NewerPuzzle } from "./NewerPuzzle.tsx";
import { PuzzleSetup, SettingUpPuzzle } from "./PuzzleSetup.tsx";
import { puzzlesTestid } from "./testids.ts";
import type { Tried } from "./useAttempt.ts";

export type BgPlayed = { log: readonly BgAction[]; clientMs: number };

type BgTried = Tried<BgPlayed, BgAttemptAnswer>;
type Sent = BgTried["sent"];

export type BgPuzzleBoardProps = {
  puzzle: BgPuzzleShown;
  /** A new one deals the same puzzle afresh, where the server serves it twice running. */
  round?: number;
  /** Names the screen for a screen reader. */
  heading: string;
  onPlayed: (played: BgPlayed) => void;
  /** This puzzle's last try and where it stands with the server; null before one. */
  tried: BgTried | null;
  onLeave: () => void;
  /** Drawn once the try's fight has been seen, or when no answer came. */
  result: (ways: { reset: () => void; view: () => void }) => ReactNode;
  /** A known line, played from the opening a move at a time; null for the player's own try. */
  solution?: readonly BgAction[] | null;
  onSolutionDone?: () => void;
  matchStatus?: ReactNode;
  turnClock?: ReactNode;
  /** R9975002: behind a button, and closed again for the next puzzle. */
  hint?: string;
};

export default function BgPuzzleBoard(props: BgPuzzleBoardProps): ReactElement {
  const { puzzle, round = 0, heading, onLeave } = props;
  const carried = useMemo(() => carriesBgPuzzle(puzzle.puzzle), [puzzle.puzzle]);
  if (!carried) return <Newer key={puzzle.id} heading={heading} onLeave={onLeave} />;
  return <Table key={`${puzzle.id} ${String(round)}`} {...props} />;
}

function Newer({ heading, onLeave }: { heading: string; onLeave: () => void }): ReactElement {
  const [reloading, setReloading] = useState<boolean | null>(null);
  useEffect(() => {
    let live = true;
    void claimUpdateReload(() => live).then((claimed) => {
      if (!live) return;
      setReloading(claimed);
      if (claimed) reloadPage();
    });
    return () => {
      live = false;
    };
  }, []);
  if (reloading === null) {
    return (
      <PuzzleSetup>
        <SettingUpPuzzle />
      </PuzzleSetup>
    );
  }
  return <NewerPuzzle reloading={reloading} heading={heading} onLeave={onLeave} />;
}

function Tools({ store, idle, onLeave, onResult, onHint }: { store: BgPuzzleStore; idle: boolean; onLeave: () => void; onResult: (() => void) | null; onHint: (() => void) | null }): ReactElement {
  return (
    <>
      <button type="button" className="button-secondary" data-testid={puzzlesTestid.undo} disabled={idle} onClick={store.undo}>
        {t("Undo")}
      </button>
      <button type="button" className="button-secondary" data-testid={puzzlesTestid.reset} disabled={idle} onClick={store.reset}>
        {t("Reset")}
      </button>
      {onHint !== null && (
        <button type="button" className="button-secondary" aria-haspopup="dialog" data-testid={puzzlesTestid.hint} onClick={onHint}>
          {t("Hint")}
        </button>
      )}
      <button type="button" className="button-secondary" data-testid={puzzlesTestid.leave} onClick={onLeave}>
        {t("Leave")}
      </button>
      {onResult !== null && (
        <button type="button" className="button-secondary" data-testid={puzzlesTestid.openResult} onClick={onResult}>
          {t("Result")}
        </button>
      )}
    </>
  );
}

function PlaybackBar({ playback, onStep, onDone }: { playback: Playback; onStep: () => void; onDone: () => void }): ReactElement {
  const { line, played, told } = playback;
  return (
    <>
      <p className="bg-hint" role="status" data-testid={puzzlesTestid.solution}>
        <span>{t("The solution: move {played} of {total}", { played: formatNumber(played), total: formatNumber(line.length) })}</span>
        {told !== null && <strong className="bg-puzzle-told">{told}</strong>}
      </p>
      <button type="button" className="button-primary" data-testid={puzzlesTestid.solutionStep} disabled={played >= line.length} onClick={onStep}>
        {t("Next move")}
      </button>
      <button type="button" className="button-secondary" data-testid={puzzlesTestid.solutionDone} onClick={onDone}>
        {t("Play it yourself")}
      </button>
    </>
  );
}

function Table({ puzzle, heading, onPlayed, tried, onLeave, result, solution = null, onSolutionDone, matchStatus, hint }: BgPuzzleBoardProps): ReactElement {
  useLocale();
  useMarkBoardShown();
  const [store] = useState(() => createBgPuzzleStore(puzzle.puzzle));
  // The same puzzle dealt again comes with the answer it had before.
  const [before] = useState(tried?.sent);
  const sent = tried === null || tried.sent === before ? null : tried.sent;
  // The board may have been played on since: the fight shown is of the moves the verdict is about.
  const judged = tried?.played.log;
  const [startedAt] = useState(() => Date.now());
  const table = useSyncExternalStore(store.subscribe, store.table, store.table);
  const { enemy, next, log, playback, fight } = table;
  /** The answer whose fight has been seen. */
  const [watched, setWatched] = useState<Sent | null>(null);
  /** The try whose result was folded away, or is over and done with. */
  const [put, setPut] = useState<{ sent: Sent; as: "folded" | "done" } | null>(null);

  useEffect(() => {
    if (sent === null || judged === undefined) return;
    if (sent.kind === "sending") store.hold();
    else if (sent.kind === "failed") store.release();
    else {
      store.fightOut(judged, sent.answer.verdict.watch.seed, () => {
        store.release();
        setWatched(sent);
      });
    }
  }, [sent, judged, store]);
  useEffect(() => {
    if (solution !== null) store.play(solution);
  }, [solution, store]);

  const [hinted, setHinted] = useState(false);
  const closeHint = (): void => {
    setHinted(false);
  };

  const waits = sent?.kind === "sending" || (sent?.kind === "answered" && watched !== sent);
  const locked = waits || solution !== null;
  const ended = sent !== null && !locked && (put?.sent === sent ? put.as : "told");
  const finish = (how: () => void): void => {
    if (sent !== null) setPut({ sent, as: "done" });
    how();
  };
  const parts: PuzzleTable = {
    enemy,
    next,
    locked,
    goal: (
      <>
        <h1 className="puzzle-heading">{heading}</h1>
        <BgGoalPlacard goal={puzzle.puzzle.goal} fights={puzzle.puzzle.seeds.length} />
        {matchStatus}
      </>
    ),
    tools: (
      <Tools
        store={store}
        idle={locked || log.length === 0}
        onLeave={onLeave}
        onHint={
          hint === undefined
            ? null
            : () => {
                setHinted(true);
              }
        }
        onResult={
          ended === "folded"
            ? () => {
                setPut(null);
              }
            : null
        }
      />
    ),
    submit: (
      <button
        type="button"
        className="button-primary bg-ready"
        data-testid={puzzlesTestid.submit}
        disabled={locked}
        onClick={() => {
          onPlayed({ log, clientMs: Math.max(0, Date.now() - startedAt) });
        }}
      >
        {t("Submit")}
      </button>
    ),
    bar:
      playback !== null ? (
        <PlaybackBar
          playback={playback}
          onStep={store.step}
          onDone={() => {
            finish(store.reset);
            onSolutionDone?.();
          }}
        />
      ) : waits ? (
        <p className="bg-hint" role="status">
          {t("Checking your solve…")}
        </p>
      ) : null,
  };
  return (
    <div data-testid={puzzlesTestid.board} data-puzzle={puzzle.id}>
      <WayOutContext.Provider value={onLeave}>
        <BattlegroundsContext.Provider value={store}>
          <PuzzleTableContext.Provider value={parts}>
            <BattlegroundsScreen />
          </PuzzleTableContext.Provider>
        </BattlegroundsContext.Provider>
      </WayOutContext.Provider>
      {hinted && hint !== undefined && (
        <Dialog
          role="dialog"
          testid={puzzlesTestid.hintText}
          title={t("Hint")}
          description={hint}
          onClose={closeHint}
          actions={[{ label: t("Close"), kind: "primary", onClick: closeHint, testid: puzzlesTestid.hintClose }]}
        />
      )}
      {ended === "told" && fight === null && sent !== null
        ? result({
            reset: () => {
              finish(store.reset);
            },
            view: () => {
              setPut({ sent, as: "folded" });
            },
          })
        : null}
    </div>
  );
}
