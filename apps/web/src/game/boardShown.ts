// R2118000: every board is Game.tsx, which marks itself here, so the shell mounts no command
// menu over a practice game or a replay, which share paths with menus.

import { useEffect, useSyncExternalStore } from "react";

let boards = 0;
const listeners = new Set<() => void>();

function emit(): void {
  for (const listener of [...listeners]) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function shown(): boolean {
  return boards > 0;
}

/** R4605000: whether a board is up now, outside a render, so a move can stay in place over it. */
export function boardShownNow(): boolean {
  return boards > 0;
}

/** R7325000: each time a board comes or goes, outside React (the window's toast stack waits while one is up). */
export function onBoardShown(listener: () => void): () => void {
  return subscribe(listener);
}

/** R2118000: marks a mounted board, so the shell knows one is up. One mark per mount. */
export function useMarkBoardShown(): void {
  useEffect(() => {
    boards += 1;
    emit();
    return () => {
      boards -= 1;
      emit();
    };
  }, []);
}

export function useBoardShown(): boolean {
  return useSyncExternalStore(subscribe, shown, shown);
}
