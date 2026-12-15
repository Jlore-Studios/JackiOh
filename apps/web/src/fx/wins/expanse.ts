// R7053000, S #4 Olivian Expanse (`expanseSwallow`): the rift it opened comes back and widens into a
// starry expanse, stars streaming out of it, until it swallows the whole board in one flash at the end
// of the hold.

import { frac, raysCue, ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_TUNING, winPiece, type WinPlanner } from "./build.ts";

export const expanse: WinPlanner = (m) => {
  const open = frac(WIN_TUNING.expanseAt, m.H);
  const cues: FxCue[] = [
    winPiece(m, WIN_BOARD, [open]),
    { ...tunedBurst(m.i, "star", WIN_BOARD, "area", open, WIN_TUNING.expanseStars), colors: m.look.colors },
    { ...tunedBurst(m.i, "void", WIN_BOARD, "ring", m.H, WIN_TUNING.expanseFlash), colors: m.look.colors },
    ringCue(m.D, "arcane", WIN_BOARD, m.H),
    raysCue(m.D, "mythic", WIN_BOARD, m.H),
    ...shakeCues(m.i, m.trauma, m.H),
  ];
  return { cues, replaces: new Set(m.entry.events) };
};
