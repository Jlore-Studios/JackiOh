// R7053000, M #20 Aestheticize the Game (`brushSeal`): the board washes to paper, broad brush strokes
// paint it shut one after another, each flicking ink, and at the end a seal stamps down over its middle,
// finished, with a puff of dust and a shake.

import { frac, ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_POINTS, WIN_TUNING, boardAt, marksOver, winPiece, type WinPlanner } from "./build.ts";

/** The strokes' first and last start, as shares of the hold. */
const STROKES_FROM = 0.1;
const STROKES_TO = 0.6;

export const seal: WinPlanner = (m) => {
  const strokes = marksOver(WIN_TUNING.strokes, m.H, STROKES_FROM, STROKES_TO);
  const stamp = frac(WIN_TUNING.sealAt, m.H);
  const cues: FxCue[] = [winPiece(m, WIN_BOARD, strokes)];
  strokes.forEach((at, k) => {
    const y = (k + 1) / (WIN_TUNING.strokes + 1);
    const x = WIN_POINTS.strokeEnds[k % WIN_POINTS.strokeEnds.length] ?? WIN_POINTS.strokeEnds[0];
    cues.push({ ...tunedBurst(m.i, "smoke", boardAt(x, y), "point", at, WIN_TUNING.strokeInk), colors: m.look.colors });
  });
  cues.push(
    { ...tunedBurst(m.i, "dust", WIN_BOARD, "ring", stamp, WIN_TUNING.sealDust), colors: m.look.colors },
    ringCue(m.D, "ember", WIN_BOARD, stamp),
    ...shakeCues(m.i, m.trauma, stamp),
  );
  return { cues, replaces: new Set(m.entry.events) };
};
