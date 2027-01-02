// R9337000: each game's puzzle board is a chunk of its own, so no Puzzles menu carries it or waits for the engine it draws
// with. A puzzle waits for both (`LazyPuzzleBoard`), and a Rush or the queue is not started before both are in.

import { createElement, useEffect, useRef, useState, type ComponentType, type ReactElement } from "react";

import { loadSceneData } from "../cards/art/sceneLoader.ts";
import { isChunkLoadFailure } from "../net/clientErrors.ts";
import type { ReadFailure } from "../net/gate.ts";
import { claimUpdateReload, reloadPage } from "../net/update.ts";
import { routeChunk } from "../routes/routeChunk.tsx";
import { loadWasm } from "../wasm/index.ts";
import { engineLoaded } from "../wasm/loadGate.ts";
import type { BgPuzzleBoardProps } from "./BgPuzzleBoard.tsx";
import type { PuzzleBoardProps } from "./PuzzleBoard.tsx";

type BoardImport<P> = () => Promise<{ default: ComponentType<P> }>;

export type BoardPart<P> = {
  /** The board once `arrived`, drawn with no fallback. */
  Arrived: (props: P) => ReactElement;
  arrived: () => boolean;
  /** The board's code, asked for once; a failed ask is forgotten, so the next asks again. */
  load: () => Promise<void>;
  /** Test seam: a new page, its board's import the test's. */
  reset: (importer?: BoardImport<P>) => void;
};

function boardPart<P extends object>(importBoard: BoardImport<P>): BoardPart<P> {
  let chunk = routeChunk(importBoard);
  let arrived = false;
  return {
    Arrived: (props) => createElement(chunk.Screen, props),
    arrived: () => arrived,
    load: () =>
      chunk.load().then(() => {
        arrived = true;
      }),
    reset: (importer = importBoard) => {
      chunk = routeChunk(importer);
      arrived = false;
    },
  };
}

export const cardBoard = boardPart<PuzzleBoardProps>(() => import("./PuzzleBoard.tsx"));
/** R9974000: a Battlegrounds puzzle's, the mode's own screens. */
export const bgBoard = boardPart<BgPuzzleBoardProps>(() => import("./BgPuzzleBoard.tsx"));

export const loadPuzzleBoard = cardBoard.load;

/** R4605000: a board gone after a deploy loads the new build, as the route's boundary does for a screen. */
export function reloadIfStale(cause: unknown): void {
  if (!isChunkLoadFailure(cause)) return;
  void claimUpdateReload().then((claimed) => {
    if (claimed) reloadPage();
  });
}

/** The engine's words for a download that failed (`EngineFailedNotice`). */
const FAILED: ReadFailure = { message: "The game didn't load. Check your connection, then try again." };

/**
 * R9337000: runs `then` once a puzzle can be played, in the same tick when it already can: a Rush's clock and the
 * queue wait for this. A failed download answers `failed`, and asking again retries it. Leaving the screen first
 * drops both.
 */
export function useWhenPlayable(): { whenPlayable: (then: () => void, failed: (failure: ReadFailure) => void) => void; waiting: boolean } {
  const [waiting, setWaiting] = useState(false);
  const shown = useRef(true);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
    };
  }, []);
  const whenPlayable = (then: () => void, failed: (failure: ReadFailure) => void): void => {
    if (cardBoard.arrived() && engineLoaded()) {
      then();
      return;
    }
    setWaiting(true);
    Promise.all([loadWasm(), loadSceneData(), loadPuzzleBoard()]).then(
      () => {
        if (!shown.current) return;
        setWaiting(false);
        then();
      },
      (cause: unknown) => {
        if (!shown.current) return;
        console.error("the puzzle's engine or board did not load", cause);
        setWaiting(false);
        failed(FAILED);
        reloadIfStale(cause);
      },
    );
  };
  return { whenPlayable, waiting };
}

export const resetPuzzleBoardForTests = cardBoard.reset;
