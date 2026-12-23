// `/dev/puzzle` (#8355, R8355000–R8355002): a puzzle pasted or loaded as JSON, played on the practice worker's one
// machine (`createPracticeHost`, `createPracticeController`) on the normal board, End turn labelled Submit and the
// judge's verdict shown once it is over. Dev and e2e builds only, like `/dev/hotseat`: players get nothing new.

import { useEffect, useMemo, useState, type ChangeEvent, type ReactElement } from "react";

import type { ActionBody } from "@jackioh/shared";

import Game from "../../game/Game.tsx";
import { CatalogContext, lookupFromDefs } from "../../game/catalog.ts";
import { navigate, paths } from "../../net/navigate.ts";
import { messageOf } from "../../net/errors.ts";
import { useControllerState } from "../../practice/aiTable.ts";
import { PRACTICE_DEFAULT_DIFFICULTY, PRACTICE_PACING } from "../../practice/config.ts";
import { createPracticeController, type PracticeController } from "../../practice/controller.ts";
import { createPracticeHost, type PracticeHost } from "../../practice/host.ts";
import type { PracticeSnapshot, PracticeStartConfig } from "../../practice/protocol.ts";
import type { Puzzle } from "../../wire/generated/Puzzle.ts";
import type { PuzzleVerdict } from "../../wire/generated/PuzzleVerdict.ts";
import { navTestid } from "../nav.tsx";

export const puzzleDevTestid = {
  paste: "puzzle-dev-paste",
  file: "puzzle-dev-file",
  start: "puzzle-dev-start",
  undo: "puzzle-dev-undo",
  reset: "puzzle-dev-reset",
  verdict: "puzzle-dev-verdict",
  problem: "puzzle-dev-problem",
} as const;

/** R8355000: the machine takes the seat and the seed from the position; these only fill the config's shape. */
function configOf(puzzle: Puzzle): PracticeStartConfig {
  return { seed: puzzle.id, difficulty: PRACTICE_DEFAULT_DIFFICULTY, humanSeat: puzzle.position.active, deck: { kind: "random" }, puzzle };
}

/** The paste box's height in lines. */
const PASTE_ROWS = 12;

type Reported = { snapshot: PracticeSnapshot; verdict: PuzzleVerdict };

export default function PuzzleDevRoute({ createHost = createPracticeHost }: { createHost?: () => PracticeHost }): ReactElement {
  const [text, setText] = useState("");
  const [controller, setController] = useState<PracticeController | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [reported, setReported] = useState<Reported | null>(null);
  const state = useControllerState(controller);
  const lookup = useMemo(() => (state.defs === null ? null : lookupFromDefs(state.defs)), [state.defs]);

  useEffect(() => () => controller?.dispose(), [controller]);

  // R8355002: the verdict of the game as it ended; an undo or a reset makes it stale.
  const over = state.phase === "over" ? state.snapshot : null;
  useEffect(() => {
    if (controller === null || over === null) return;
    let live = true;
    controller.puzzleReport().then(
      ({ verdict }) => {
        if (live) setReported({ snapshot: over, verdict });
      },
      (cause: unknown) => {
        if (live) setProblem(messageOf(cause));
      },
    );
    return () => {
      live = false;
    };
  }, [controller, over]);
  const verdict = reported !== null && reported.snapshot === over ? reported.verdict : null;

  function start(): void {
    let puzzle: Puzzle;
    try {
      puzzle = JSON.parse(text) as Puzzle;
    } catch (cause) {
      setProblem(`The puzzle is not JSON: ${messageOf(cause)}`);
      return;
    }
    const next = createPracticeController({ host: createHost(), pacing: PRACTICE_PACING });
    setProblem(null);
    setController(next);
    void next.start(configOf(puzzle));
  }

  function load(event: ChangeEvent<HTMLInputElement>): void {
    const file = event.target.files?.[0];
    if (file === undefined) return;
    file.text().then(setText, (cause: unknown) => {
      setProblem(messageOf(cause));
    });
  }

  function rewind(run: (held: PracticeController) => Promise<void>): void {
    if (controller === null) return;
    run(controller).then(
      () => {
        setProblem(null);
      },
      (cause: unknown) => {
        setProblem(messageOf(cause));
      },
    );
  }

  const snapshot = state.snapshot;
  const failure = state.phase === "failed" ? state.failure : null;
  const onAction = (body: ActionBody): void => controller?.act(body);
  const board =
    snapshot === null || lookup === null ? null : (
      <CatalogContext.Provider value={lookup}>
        <Game
          view={snapshot.view}
          legal={snapshot.legal}
          onAction={onAction}
          heading="Puzzle"
          error={snapshot.error}
          forecast={snapshot.forecast}
          endTurnLabel="Submit"
          showOfferDraw={false}
          // R8352001: a puzzle game refuses setAutoEndTurn, so the player's setting must not ask it to.
          autoEndTurn={false}
        />
      </CatalogContext.Provider>
    );

  return (
    <div className="app-shell app-shell--wide">
      <header className="hotseat-bar">
        <button type="button" className="link-button" data-testid={navTestid.back} onClick={() => navigate(paths.landing)}>
          ← Back
        </button>
        <button type="button" data-testid={puzzleDevTestid.undo} disabled={controller === null} onClick={() => rewind((held) => held.undo())}>
          Undo
        </button>
        <button type="button" data-testid={puzzleDevTestid.reset} disabled={controller === null} onClick={() => rewind((held) => held.reset())}>
          Reset
        </button>
        {verdict === null ? null : (
          <span data-testid={puzzleDevTestid.verdict} data-solved={verdict.solved}>
            {verdict.solved ? "Solved" : "Not solved"}: {verdict.reason}
          </span>
        )}
      </header>
      {problem === null && failure === null ? null : (
        <p className="notice" role="alert" data-testid={puzzleDevTestid.problem}>
          {problem ?? failure}
        </p>
      )}
      {board}
      {snapshot !== null ? null : (
        <section className="notice">
          <label>
            Puzzle JSON
            <textarea data-testid={puzzleDevTestid.paste} rows={PASTE_ROWS} value={text} onChange={(event) => setText(event.target.value)} />
          </label>
          <input type="file" accept="application/json,.json" data-testid={puzzleDevTestid.file} onChange={load} />
          <button type="button" data-testid={puzzleDevTestid.start} onClick={start}>
            Start
          </button>
        </section>
      )}
    </div>
  );
}
