// One puzzle on the practice machine (R8355000), for every screen that plays one: its controller, the take-backs, the
// report once it ends, and a known solution played out on the board (R8360002). The worker holds the game and the
// judge's verdict (rule 7); a screen holds snapshots and sends the report where its mode wants it.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import type { Action, ActionBody, PlayerView } from "@jackioh/shared";

import { reducedMotionNow } from "../game/animations.ts";
import { messageOf } from "../net/errors.ts";
import { useControllerState, usePacedTable } from "../practice/aiTable.ts";
import { PRACTICE_DEFAULT_DIFFICULTY, PRACTICE_PACING, PRACTICE_PACING_REDUCED, type PracticePacing } from "../practice/config.ts";
import { createPracticeController, type PracticeController, type PracticeControllerState, type PuzzleReport } from "../practice/controller.ts";
import { createPracticeHost, type PracticeHost } from "../practice/host.ts";
import type { PracticeSnapshot, PracticeStartConfig } from "../practice/protocol.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import { PUZZLE_SOLUTION_STEP_MS } from "./config.ts";
import { winSolves } from "./words.ts";

/** R8355000: the machine takes the seat and the seed from the position; these only fill the config's shape. */
function configOf(puzzle: Puzzle): PracticeStartConfig {
  return { seed: puzzle.id, difficulty: PRACTICE_DEFAULT_DIFFICULTY, humanSeat: puzzle.position.active, deck: { kind: "random" }, puzzle };
}

/** R8360002: where a win solves nothing it plays as a submitted puzzle does, so no Victory stands over "Not solved". */
function asPuzzleEnd(view: PlayerView, goal: PuzzleGoal): PlayerView {
  if (view.result === null || view.result.winner !== view.viewer || winSolves(goal)) return view;
  const end = { winner: "draw", reason: "puzzle-submitted" } as const;
  return { ...view, result: end, events: view.events.map((event) => (event.type === "gameOver" ? { ...event, ...end } : event)) };
}

/** A logged action as the intent the page sends: the seat and the nonce are the machine's to add. */
function intentOf(action: Action): ActionBody {
  const { playerId, nonce, ...body } = action;
  void playerId;
  void nonce;
  return body;
}

function boardSettled(root: HTMLElement): boolean {
  return root.querySelector("[data-animating]") === null && document.querySelector("[data-showcase]") === null;
}

/** A solution being shown: its moves, and how many are out. */
type Showing = { log: readonly Action[]; at: number };

export type PuzzleGameSetup = {
  puzzle: Puzzle;
  hostFactory?: () => PracticeHost;
  pacing?: PracticePacing;
};

export type PuzzleGame = {
  state: PracticeControllerState;
  /** The view the board draws; null until the first snapshot. */
  view: PlayerView | null;
  /** The machine's verdict and log once the player's own turn has ended; null while it plays or shows a solution. */
  report: PuzzleReport | null;
  /** Why the last take-back or report was refused. */
  problem: string | null;
  /** The actions there are to take back. */
  moves: number;
  showingSolution: boolean;
  act: (body: ActionBody) => void;
  undo: () => void;
  reset: () => void;
  showSolution: (log: readonly Action[]) => void;
  /** Builds the puzzle again after a stop. */
  restart: () => void;
  /** Milliseconds since the puzzle was first on the board, for the attempt's `clientMs`. */
  elapsedMs: () => number;
  /** The board's own root, which the pacing waits on. */
  mountBoard: (root: HTMLDivElement | null) => void;
};

export function usePuzzleGame({ puzzle, hostFactory = createPracticeHost, pacing }: PuzzleGameSetup): PuzzleGame {
  const setup = useRef({ puzzle, hostFactory, pacing });
  useLayoutEffect(() => {
    setup.current = { puzzle, hostFactory, pacing };
  });

  const [builds, setBuilds] = useState(0);
  const [controller, setController] = useState<PracticeController | null>(null);
  useEffect(() => {
    const { puzzle: asked, hostFactory: make, pacing: pace } = setup.current;
    const next = createPracticeController({
      host: make(),
      pacing: pace ?? (reducedMotionNow() ? PRACTICE_PACING_REDUCED : PRACTICE_PACING),
    });
    setController(next);
    void next.start(configOf(asked));
    return () => {
      next.dispose();
      setController((current) => (current === next ? null : current));
    };
  }, [puzzle.id, builds]);

  const state = useControllerState(controller);
  const [boardRoot, setBoardRoot] = useState<HTMLDivElement | null>(null);
  usePacedTable(boardRoot, controller);

  const snapshot = state.snapshot;
  const shownView = snapshot?.view ?? null;
  const goal = puzzle.goal;
  const view = useMemo(() => (shownView === null ? null : asPuzzleEnd(shownView, goal)), [shownView, goal]);

  const firstShown = useRef<number | null>(null);
  const started = snapshot !== null;
  useEffect(() => {
    if (started) firstShown.current ??= Date.now();
  }, [started]);
  const elapsedMs = useCallback(() => (firstShown.current === null ? 0 : Date.now() - firstShown.current), []);

  const [showing, setShowing] = useState<Showing | null>(null);
  // Said of the snapshot it was refused on, so the player's next move clears it.
  const [problem, setProblem] = useState<{ snapshot: PracticeSnapshot | null; text: string } | null>(null);

  // R8355002: the report of the game as it ended; a take-back reopens it, so the snapshot tells a stale one.
  const [reported, setReported] = useState<{ snapshot: PracticeSnapshot; report: PuzzleReport } | null>(null);
  const over = state.phase === "over" && showing === null ? snapshot : null;
  useEffect(() => {
    if (controller === null || over === null) return;
    let live = true;
    controller.puzzleReport().then(
      (report) => {
        if (live) setReported({ snapshot: over, report });
      },
      (cause: unknown) => {
        if (live) setProblem({ snapshot: over, text: messageOf(cause) });
      },
    );
    return () => {
      live = false;
    };
  }, [controller, over]);

  const rewind = useCallback(
    (run: (held: PracticeController) => Promise<void>): void => {
      if (controller === null) return;
      setProblem(null);
      // No more of its moves; it stays shown until the board is back, or its end would read as the player's.
      setShowing((held) => (held === null ? null : { ...held, at: held.log.length }));
      run(controller).then(
        () => {
          setShowing(null);
        },
        (cause: unknown) => {
          setProblem({ snapshot: controller.getState().snapshot, text: messageOf(cause) });
        },
      );
    },
    [controller],
  );

  const showSolution = useCallback(
    (log: readonly Action[]): void => {
      if (controller === null) return;
      setProblem(null);
      controller.reset().then(
        () => {
          setShowing({ log, at: 0 });
        },
        (cause: unknown) => {
          setProblem({ snapshot: controller.getState().snapshot, text: messageOf(cause) });
        },
      );
    },
    [controller],
  );

  // R8360002: one move at a time, each once the board has settled from the one before.
  useEffect(() => {
    if (showing === null || controller === null || boardRoot === null) return;
    const move = showing.log[showing.at];
    if (move === undefined) return;
    const timer = window.setInterval(() => {
      if (!boardSettled(boardRoot)) return;
      window.clearInterval(timer);
      controller.act(intentOf(move));
      setShowing({ ...showing, at: showing.at + 1 });
    }, PUZZLE_SOLUTION_STEP_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [showing, controller, boardRoot]);

  return {
    state,
    view,
    report: reported !== null && reported.snapshot === over ? reported.report : null,
    problem: problem !== null && problem.snapshot === snapshot ? problem.text : null,
    moves: snapshot?.moves ?? 0,
    showingSolution: showing !== null,
    act: useCallback((body: ActionBody) => controller?.act(body), [controller]),
    undo: useCallback(() => {
      rewind((held) => held.undo());
    }, [rewind]),
    reset: useCallback(() => {
      rewind((held) => held.reset());
    }, [rewind]),
    showSolution,
    restart: useCallback(() => {
      setShowing(null);
      setProblem(null);
      setBuilds((count) => count + 1);
    }, []),
    elapsedMs,
    mountBoard: setBoardRoot,
  };
}
