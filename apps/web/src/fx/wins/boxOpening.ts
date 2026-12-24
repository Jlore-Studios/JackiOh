// R7053000, PB #16 The Puzzle Box (`boxOpening`, R8364004): its latches spring one after another, then the lid
// lifts and the light inside pours out over the board.

import { frac, raysCue, ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_POINTS, WIN_TUNING, boardAt, marksOver, winPiece, type WinPlanner } from "./build.ts";

/** The latches' first and last, as shares of the hold. */
const LATCHES_FROM = 0.15;
const LATCHES_TO = 0.55;

export const boxOpening: WinPlanner = (m) => {
  const latches = marksOver(WIN_TUNING.latches, m.H, LATCHES_FROM, LATCHES_TO);
  const open = frac(WIN_TUNING.lidAt, m.H);
  const cues: FxCue[] = [winPiece(m, WIN_BOARD, latches)];
  latches.forEach((at, k) => {
    const x = WIN_POINTS.latchSpan[0] + (k * (WIN_POINTS.latchSpan[1] - WIN_POINTS.latchSpan[0])) / (WIN_TUNING.latches - 1);
    cues.push({ ...tunedBurst(m.i, "sparkle", boardAt(x, WIN_POINTS.latchRow), "point", at, WIN_TUNING.latchSpark), colors: m.look.colors });
  });
  cues.push(
    { ...tunedBurst(m.i, "holy", WIN_BOARD, "ring", open, WIN_TUNING.boxLight), colors: m.look.colors },
    ringCue(m.D, "holy", WIN_BOARD, open),
    raysCue(m.D, "holy", WIN_BOARD, open),
    ...shakeCues(m.i, m.trauma, open),
  );
  return { cues, replaces: new Set(m.entry.events) };
};
