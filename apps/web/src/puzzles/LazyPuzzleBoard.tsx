// R9337000: a puzzle on the board, from a screen that draws without the engine. The engine's module and the board's
// code are asked for together as it mounts; until both are in it shows the board's own setup screen, and a failed
// download shows one notice there, whose Try again asks for what failed.

import { useEffect, useState, type ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { EngineFailedNotice } from "../wasm/EngineFailedNotice.tsx";
import { useEngineLoad } from "../wasm/useEngineReady.ts";
import { ArrivedBoard, boardArrived, loadPuzzleBoard, reloadIfStale } from "./boardChunk.ts";
import type { PuzzleBoardProps } from "./PuzzleBoard.tsx";
import { PuzzleSetup, SettingUpPuzzle } from "./PuzzleSetup.tsx";
import { puzzlesTestid } from "./testids.ts";

type Code = "loading" | "ready" | "failed";

export function LazyPuzzleBoard(props: PuzzleBoardProps): ReactElement {
  useLocale();
  const engine = useEngineLoad();
  const [code, setCode] = useState<Code>(() => (boardArrived() ? "ready" : "loading"));
  useEffect(() => {
    if (code !== "loading") return undefined;
    let live = true;
    loadPuzzleBoard().then(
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
  }, [code]);

  // Neither goes back once in, so a drawn board stays drawn.
  if (engine.ready && code === "ready") return <ArrivedBoard {...props} />;
  return (
    <PuzzleSetup matchStatus={props.matchStatus} turnClock={props.turnClock}>
      {engine.failed || code === "failed" ? (
        <>
          <EngineFailedNotice
            retry={() => {
              engine.retry();
              setCode((now) => (now === "failed" ? "loading" : now));
            }}
          />
          <button type="button" className="button-secondary" data-testid={puzzlesTestid.leave} onClick={props.onLeave}>
            {t("Leave")}
          </button>
        </>
      ) : (
        <SettingUpPuzzle />
      )}
    </PuzzleSetup>
  );
}
