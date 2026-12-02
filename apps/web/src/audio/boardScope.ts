// R5633000: the mounted board's audio scope, shared with its clock and emote lines. `Game`
// provides the scope `useGameAudio` opened; the clock alarm (`useTurnClockAlarm`) and the board's
// emote lines (`playEmote` in `Game`) send through it, so a board that leaves cuts the voice lines
// and effects it started. Outside a board (menus, previews) the context is null and callers fall
// back to the engine.

import { createContext, useContext } from "react";

import type { AudioScope } from "./types.ts";

export const BoardScopeContext = createContext<AudioScope | null>(null);

export function useBoardScope(): AudioScope | null {
  return useContext(BoardScopeContext);
}
