// R5633000: the mounted board's audio scope, for its clock alarm and emote lines, so a leaving board cuts
// what it started. Outside a board it is null and callers use the engine.

import { createContext, useContext } from "react";

import type { AudioScope } from "./types.ts";

export const BoardScopeContext = createContext<AudioScope | null>(null);

export function useBoardScope(): AudioScope | null {
  return useContext(BoardScopeContext);
}
