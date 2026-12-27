// A puzzle on the board (#8360, §17.7), for every puzzle mode: the goal's placard, End turn as Submit, Undo and Reset,
// the judge's verdict handed up once a Submit, and a known solution played move by move (R8360003). The worker holds
// the game and judges it (rule 7); the screen around it says what a try is worth. Between two puzzles the last board
// drawn stays up, taking no move (§17.12). A puzzle newer than the page is never started: the page loads the newer
// build, or says it needs one (R9308000). A chunk of its own, drawn through `LazyPuzzleBoard` (R9337000).

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactElement, type ReactNode } from "react";

import type { Action, ActionBody } from "@jackioh/shared";

import "../auth/tavern.css";
import Game from "../game/Game.tsx";
import { reducedMotionNow } from "../game/animations.ts";
import { getAudioEngine } from "../audio/index.ts";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import { getFxSettings } from "../fx/settings.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { claimUpdateReload, reloadPage } from "../net/update.ts";
import { useBoardAnimating, useControllerState, usePacedTable } from "../practice/aiTable.ts";
import { PRACTICE_PACING, PRACTICE_PACING_REDUCED } from "../practice/config.ts";
import { createPracticeController, type PracticeController } from "../practice/controller.ts";
import { usePracticeDevHandle } from "../practice/devHandle.ts";
import { createPracticeHost, type PracticeHost } from "../practice/host.ts";
import type { PracticeSnapshot } from "../practice/protocol.ts";
import "../practice/practice.css";
import { PageTitle } from "../routes/PageTitle.tsx";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import { PUZZLE_EXECUTION_MS, PUZZLE_RESULT_DELAY_MS, PUZZLE_SUBMIT_BEAT_MS } from "./config.ts";
import { bodyOf, carriesPuzzle, puzzleConfig, type PuzzlePlayed } from "./game.ts";
import { PuzzleSetup, SettingUpPuzzle } from "./PuzzleSetup.tsx";
import { GoalPlacard } from "./GoalPlacard.tsx";
import { puzzlesTestid } from "./testids.ts";
import "./puzzles.css";

export type PuzzleBoardProps = {
  puzzle: Puzzle;
  /** A new one deals the same puzzle afresh, where the server serves it twice running. */
  round?: number;
  /** Names the screen for a screen reader. */
  heading: string;
  /** Once per finished try, when its report arrives; never for the solution's own moves. */
  onPlayed: (played: PuzzlePlayed) => void;
  onLeave: () => void;
  /** Drawn over the finished board once it has settled and its report has arrived; `reset` puts the opening back and `view`
   * folds it away. */
  result?: (ways: { reset: () => void; view: () => void }) => ReactNode;
  /** R8360003: a known line, played from the opening a move at a time; null for the player's own try. */
  solution?: readonly Action[] | null;
  onSolutionDone?: () => void;
  turnClock?: ReactNode;
  matchStatus?: ReactNode;
  hostFactory?: () => PracticeHost;
};

const NO_MOVES: readonly ActionBody[] = [];

/** What the board was last drawn from, kept while `machine` starts the next puzzle. */
type Frame = {
  machine: PracticeController;
  dealt: string;
  puzzle: Puzzle;
  snapshot: PracticeSnapshot;
  lookup: ReturnType<typeof lookupFromDefs>;
};

export function PuzzleBoard({
  puzzle,
  round = 0,
  heading,
  onPlayed,
  onLeave,
  result,
  solution = null,
  onSolutionDone,
  turnClock,
  matchStatus,
  hostFactory = createPracticeHost,
}: PuzzleBoardProps): ReactElement {
  useLocale();
  const latest = useRef({ puzzle, onPlayed, hostFactory });
  useLayoutEffect(() => {
    latest.current = { puzzle, onPlayed, hostFactory };
  });
  // One object for the screen's life, so the next puzzle's board keeps the music going (R4606000).
  const [musicKey] = useState(() => ({}));
  const [restart, setRestart] = useState(0);
  const startedAt = useRef(0);
  const dealt = `${puzzle.id} ${String(round)}`;
  // One worker for the screen's life: the next puzzle starts on it, so the engine is not loaded again.
  const [machine, setMachine] = useState<PracticeController | null>(null);
  useEffect(() => {
    const next = createPracticeController({
      host: latest.current.hostFactory(),
      pacing: reducedMotionNow() ? PRACTICE_PACING_REDUCED : PRACTICE_PACING,
    });
    setMachine(next);
    return () => {
      next.dispose();
      setMachine((current) => (current === next ? null : current));
    };
  }, [restart]);
  const [held, setHeld] = useState<{ controller: PracticeController; dealt: string } | null>(null);
  // R9308000: a puzzle this build does not carry, once the deployed version has been read.
  const [newer, setNewer] = useState<{ dealt: string; reloading: boolean } | null>(null);
  useEffect(() => {
    if (machine === null) return undefined;
    let live = true;
    if (carriesPuzzle(latest.current.puzzle)) {
      // Answered whether it started or failed, so the failure is drawn too.
      void machine.start(puzzleConfig(latest.current.puzzle)).then(() => {
        if (!live) return;
        startedAt.current = Date.now();
        setHeld({ controller: machine, dealt });
      });
    } else {
      void claimUpdateReload(() => live).then((reloading) => {
        if (!live) return;
        setNewer({ dealt, reloading });
        if (reloading) reloadPage();
      });
    }
    return () => {
      live = false;
    };
  }, [machine, dealt]);
  const controller = held !== null && held.controller === machine && held.dealt === dealt ? held.controller : null;
  const state = useControllerState(controller);
  const [boardRoot, setBoardRoot] = useState<HTMLDivElement | null>(null);
  usePacedTable(boardRoot, controller);
  usePracticeDevHandle(controller);
  const lookup = useMemo(() => (state.defs === null ? null : lookupFromDefs(state.defs)), [state.defs]);

  // R8360003: the solution starts from the opening; `played` counts its moves sent.
  const [shown, setShown] = useState<{ line: readonly Action[]; controller: PracticeController; played: number } | null>(null);
  const showing = solution !== null && shown !== null && shown.line === solution && shown.controller === controller ? shown : null;
  useEffect(() => {
    if (solution === null || controller === null) return undefined;
    let live = true;
    const begin = (): void => {
      if (live) setShown({ line: solution, controller, played: 0 });
    };
    // Nothing to take back is the opening already.
    controller.reset().then(begin, begin);
    return () => {
      live = false;
    };
  }, [solution, controller]);

  const over = state.phase === "over" ? state.snapshot : null;
  const [problem, setProblem] = useState<{ over: PracticeSnapshot; message: string } | null>(null);
  const mine = over !== null && solution === null ? over : null;
  // The finished board whose report has arrived: until then the screen still holds the try before (R8360001).
  const [report, setReport] = useState<{ over: PracticeSnapshot; solved: boolean } | null>(null);
  const reported = report !== null && report.over === mine ? report : null;
  useEffect(() => {
    if (controller === null || mine === null) return undefined;
    let live = true;
    const clientMs = Math.max(0, Date.now() - startedAt.current);
    controller.puzzleReport().then(
      (report) => {
        if (!live) return;
        // Both updates in one callback, so no frame has this board's report and the last try's verdict.
        setReport({ over: mine, solved: report.verdict.solved });
        // R9269003: a hero that fell sounds its own victory; a Submit's execution has none to sound it.
        if (report.verdict.solved && mine.view.result?.reason === "puzzle-submitted") getAudioEngine().playSfx("victory");
        latest.current.onPlayed({ ...report, clientMs, heroFell: mine.view.you.hero.health <= 0 });
      },
      (cause: unknown) => {
        if (live) setProblem({ over: mine, message: messageOf(cause) });
      },
    );
    return () => {
      live = false;
    };
  }, [controller, mine]);

  // The result waits for the board to settle, and for Victory or Defeat when the game named a winner.
  const animating = useBoardAnimating(boardRoot);
  // R9269002: the machine says Submit solves the board as it stands, so it submits itself once the last move has played out.
  const submits = state.phase !== "over" && solution === null && state.snapshot?.submits === true ? state.snapshot : null;
  useEffect(() => {
    if (submits === null || controller === null || animating) return undefined;
    const timer = setTimeout(() => {
      if (boardRoot?.querySelector("[data-animating]") != null) return;
      controller.act({ type: "endTurn" });
    }, PUZZLE_SUBMIT_BEAT_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [submits, controller, animating, boardRoot]);
  const executes = reported?.solved === true && mine?.view.result?.reason === "puzzle-submitted";
  const [settled, setSettled] = useState<PracticeSnapshot | null>(null);
  const [folded, setFolded] = useState<PracticeSnapshot | null>(null);
  useEffect(() => {
    if (mine === null || animating || reported === null) return undefined;
    const quiet = reducedMotionNow() || getFxSettings().intensity === "off";
    const submitted = mine.view.result?.reason === "puzzle-submitted";
    const plays = submitted ? (executes ? PUZZLE_EXECUTION_MS : 0) : PUZZLE_RESULT_DELAY_MS;
    const timer = setTimeout(() => {
      if (boardRoot?.querySelector("[data-animating]") != null) return;
      setSettled(mine);
    }, quiet ? 0 : plays);
    return () => {
      clearTimeout(timer);
    };
  }, [mine, animating, reported, executes, boardRoot]);

  const reset = useCallback((): void => {
    // A refusal means there is nothing to take back.
    controller?.reset().catch(() => undefined);
  }, [controller]);
  const undo = useCallback((): void => {
    controller?.undo().catch(() => undefined);
  }, [controller]);
  const onAction = useCallback(
    (body: ActionBody): void => {
      if (submits === null) controller?.act(body);
    },
    [controller, submits],
  );
  const onStep = (): void => {
    const next = showing?.line[showing.played];
    if (showing === null || next === undefined) return;
    showing.controller.act(bodyOf(next));
    setShown({ ...showing, played: showing.played + 1 });
  };
  const onDone = (): void => {
    controller?.reset().catch(() => undefined);
    onSolutionDone?.();
  };

  const snapshot = state.snapshot;
  const live: Frame | null =
    controller === null || snapshot === null || lookup === null ? null : { machine: controller, dealt, puzzle, snapshot, lookup };
  // Kept while rendering (React's "adjust state while rendering" pattern), so no frame between two puzzles is without it.
  const [last, setLast] = useState<Frame | null>(null);
  if (live !== null && (last === null || last.snapshot !== live.snapshot || last.dealt !== live.dealt)) setLast(live);
  // A worker that was replaced (Try again) has no board to keep.
  const frame = live ?? (last !== null && last.machine === machine ? last : null);
  // Before the held board, which would hide it.
  if (newer !== null && newer.dealt === dealt) {
    return (
      <div className="app-shell tavern one-screen practice practice--lobby">
        <div className="practice-stage">
          {newer.reloading ? (
            <p className="notice" role="alert" data-testid={puzzlesTestid.updating}>
              {t("JackiOh was just updated. Loading the new version…")}
            </p>
          ) : (
            <>
              <PageTitle>{heading}</PageTitle>
              <p className="notice" role="alert" data-testid={puzzlesTestid.outdated}>
                {t("This puzzle needs a newer version of the game. Reload the page in a moment to get it.")}
              </p>
              <button type="button" className="practice-play button-primary" data-testid={puzzlesTestid.outdatedReload} onClick={() => reloadPage()}>
                {t("Reload")}
              </button>
              <button type="button" className="button-secondary" data-testid={puzzlesTestid.leave} onClick={onLeave}>
                {t("Leave")}
              </button>
            </>
          )}
        </div>
      </div>
    );
  }
  if (state.phase === "failed") {
    return (
      <div className="app-shell tavern one-screen practice practice--lobby">
        <div className="practice-stage">
          <PageTitle>{t("The puzzle stopped")}</PageTitle>
          <p className="notice" role="alert" data-testid={puzzlesTestid.failed}>
            {t(state.failure ?? "Something went wrong while the game was running.")}
          </p>
          <button type="button" className="practice-play button-primary" data-testid={puzzlesTestid.retry} onClick={() => setRestart((count) => count + 1)}>
            {t("Try again")}
          </button>
          <button type="button" className="button-secondary" data-testid={puzzlesTestid.leave} onClick={onLeave}>
            {t("Leave")}
          </button>
        </div>
      </div>
    );
  }
  if (frame === null) {
    return (
      <PuzzleSetup matchStatus={matchStatus} turnClock={turnClock}>
        <SettingUpPuzzle />
      </PuzzleSetup>
    );
  }

  const total = showing?.line.length ?? 0;
  const banner =
    showing === null && (problem === null || problem.over !== over) ? null : (
      <div className="puzzle-banner">
        {showing === null ? null : (
          <div className="puzzle-banner__solution" data-testid={puzzlesTestid.solution}>
            <span role="status">{t("The solution: move {played} of {total}", { played: formatNumber(showing.played), total: formatNumber(total) })}</span>
            <button type="button" className="button-primary" data-testid={puzzlesTestid.solutionStep} disabled={showing.played >= total} onClick={onStep}>
              {t("Next move")}
            </button>
            <button type="button" className="button-secondary" data-testid={puzzlesTestid.solutionDone} onClick={onDone}>
              {t("Play it yourself")}
            </button>
          </div>
        )}
        {problem === null || problem.over !== over ? null : (
          <p className="notice" role="alert">
            {t("The puzzle's result couldn't be read: {reason}", { reason: t(problem.message) })}
          </p>
        )}
      </div>
    );
  // R9689005: beside the board, over End turn, where it covers no card.
  const side = (
    <div className="puzzle-side">
      <GoalPlacard goal={frame.puzzle.goal} view={frame.snapshot.view} />
      {matchStatus}
    </div>
  );
  // A held board's buttons and moves go nowhere: with no `controller`, nothing above sends.
  const idle = live === null || solution !== null;
  // R8355001: with no accepted action there is nothing to take back, and the solution's moves are not the player's.
  const nothingToRewind = idle || frame.snapshot.canRewind !== true;
  const controls = (
    <>
      <button type="button" className="control" data-testid={puzzlesTestid.undo} disabled={nothingToRewind} onClick={undo}>
        {t("Undo")}
      </button>
      <button type="button" className="control" data-testid={puzzlesTestid.reset} disabled={nothingToRewind} onClick={reset}>
        {t("Reset")}
      </button>
      <button type="button" className="control" data-testid={puzzlesTestid.leave} onClick={onLeave}>
        {t("Leave")}
      </button>
    </>
  );
  const drawn = result !== undefined && mine !== null && settled === mine && reported !== null;
  return (
    <div className="app-shell app-shell--wide practice practice--game" data-testid={puzzlesTestid.board} data-puzzle={frame.puzzle.id}>
      <h1 className="puzzle-heading">{heading}</h1>
      <div className="practice-board practice-table" ref={setBoardRoot}>
        <CatalogContext.Provider value={frame.lookup}>
          <Game
            key={frame.dealt}
            view={frame.snapshot.view}
            legal={idle || submits !== null ? NO_MOVES : frame.snapshot.legal}
            onAction={onAction}
            error={frame.snapshot.error}
            forecast={frame.snapshot.forecast}
            endTurnLabel={t("Submit")}
            showOfferDraw={false}
            // R8352001: a puzzle game refuses setAutoEndTurn, so the player's setting must not ask it to.
            autoEndTurn={false}
            trackStats={false}
            wearCosmetics
            musicKey={musicKey}
            boardNotice={banner}
            controlExtras={controls}
            turnClock={turnClock}
            matchStatus={side}
            matchStatusStays
            resultForm="chip"
            onOpenResult={drawn && folded === mine ? () => setFolded(null) : undefined}
            openResultTestId={puzzlesTestid.openResult}
            execute={executes}
            concedeBody={t("This try ends here and counts as not solved.")}
          />
        </CatalogContext.Provider>
      </div>
      {drawn && folded !== mine ? result({ reset, view: () => setFolded(mine) }) : null}
    </div>
  );
}

/** The chunk `boardChunk.ts` asks for. */
export default PuzzleBoard;
