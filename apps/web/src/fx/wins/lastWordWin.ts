// R7053000, S #4.4 Last Word (`frozenShatter`): its controller loses. Rime creeps over the board as the
// strike freezes, the frozen hero (the losing side's) cracks partway through the hold, and at its end the
// whole frame shatters into shards with a hard shake. Not the set piece its trap plays (`lastWord`).

import { FX_CRACK_TAIL_MS } from "../constants.ts";
import { frac, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_TUNING, heroOf, winPiece, type WinPlanner } from "./build.ts";

export const lastWordWin: WinPlanner = (m) => {
  const crack = frac(WIN_TUNING.rimeCrackAt, m.H);
  const hero = heroOf(m.loser);
  const cues: FxCue[] = [
    winPiece(m, WIN_BOARD, [crack]),
    { kind: "crack", at: hero, delayMs: crack, durationMs: m.D - crack + FX_CRACK_TAIL_MS },
    { kind: "fracture", at: WIN_BOARD, delayMs: m.H, durationMs: m.D - m.H + FX_CRACK_TAIL_MS },
    { ...tunedBurst(m.i, "frost", WIN_BOARD, "ring", m.H, WIN_TUNING.shatterShards), colors: m.look.colors },
    ...shakeCues(m.i, m.trauma, m.H),
  ];
  return { cues, replaces: new Set(m.entry.events) };
};
