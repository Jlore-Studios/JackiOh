// R7053000, FvH #196 Plagiarized: Singularity (`photocopyHorizon`): a copy of a black hole, not the real
// one (IA #216.1's `eventCollapse`). The board goes grey as toner, the copier's light passes over it top
// to bottom, a smudged horizon prints in its middle and the copy jams in a smear and a shake.

import { frac, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_TUNING, winPiece, type WinPlanner } from "./build.ts";

export const plagiarized: WinPlanner = (m) => {
  const scan = frac(WIN_TUNING.scanAt, m.H);
  const smudge = frac(WIN_TUNING.smudgeAt, m.H);
  const cues: FxCue[] = [
    winPiece(m, WIN_BOARD, [scan, smudge]),
    { ...tunedBurst(m.i, "dust", WIN_BOARD, "area", scan, WIN_TUNING.toner), colors: m.look.colors },
    { ...tunedBurst(m.i, "smoke", WIN_BOARD, "ring", smudge, WIN_TUNING.toner), colors: m.look.colors },
    { kind: "fracture", at: WIN_BOARD, delayMs: m.H, durationMs: m.D - m.H },
    ...shakeCues(m.i, m.trauma, smudge),
  ];
  return { cues, replaces: new Set(m.entry.events) };
};
