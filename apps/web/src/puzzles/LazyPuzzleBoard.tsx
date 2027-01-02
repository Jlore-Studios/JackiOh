// R9337000: a puzzle on the board, from a screen that draws without the engine. The engine's module and the board's
// code are asked for together as it mounts; until both are in it shows the board's own setup screen, and a failed
// download shows one notice there, whose Try again asks for what failed.

import { useEffect, useState, type ReactElement, type ReactNode } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { EngineFailedNotice } from "../wasm/EngineFailedNotice.tsx";
import { useEngineLoad } from "../wasm/useEngineReady.ts";
import type { BgPuzzleBoardProps } from "./BgPuzzleBoard.tsx";
import { bgBoard, cardBoard, reloadIfStale, type BoardPart } from "./boardChunk.ts";
import type { PuzzleBoardProps } from "./PuzzleBoard.tsx";
import { PuzzleSetup, SettingUpPuzzle } from "./PuzzleSetup.tsx";
import { puzzlesTestid } from "./testids.ts";

type Code = "loading" | "ready" | "failed";

type BoardProps = { matchStatus?: ReactNode; turnClock?: ReactNode; onLeave: () => void };

export function LazyPuzzleBoard(props: PuzzleBoardProps): ReactElement {
  return <WhenIn part={cardBoard} board={props} />;
}

export function LazyBgPuzzleBoard(props: BgPuzzleBoardProps): ReactElement {
  return <WhenIn part={bgBoard} board={props} />;
}

function WhenIn<P extends BoardProps>({ part, board }: { part: BoardPart<P>; board: P }): ReactElement {
  useLocale();
  const engine = useEngineLoad();
  const [code, setCode] = useState<Code>(() => (part.arrived() ? "ready" : "loading"));
  useEffect(() => {
    if (code !== "loading") return undefined;
    let live = true;
    part.load().then(
      () => {
        if (live) setCode("ready");
      },
      (cause: unknown) => {
        if (!live) return;
        console.error("the puzzle board did not load", cause);
        setCode("failed");
        reloadIfStale(cause);
      },
    );
    return () => {
      live = false;
    };
  }, [part, code]);

  // Neither goes back once in, so a drawn board stays drawn.
  if (engine.ready && code === "ready") return <part.Arrived {...board} />;
  return (
    <PuzzleSetup matchStatus={board.matchStatus} turnClock={board.turnClock}>
      {engine.failed || code === "failed" ? (
        <>
          <EngineFailedNotice
            retry={() => {
              engine.retry();
              setCode((now) => (now === "failed" ? "loading" : now));
            }}
          />
          <button type="button" className="button-secondary" data-testid={puzzlesTestid.leave} onClick={board.onLeave}>
            {t("Leave")}
          </button>
        </>
      ) : (
        <SettingUpPuzzle />
      )}
    </PuzzleSetup>
  );
}
