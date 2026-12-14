// R7053000, S #148.1 Edge of the Universe (`edgeTear`): the frame tears open down its middle, light pours
// through the rent, and the fleeing hero escapes up through it, a trail behind, as the board shakes. Both
// faces (a draw left behind, `fled`, or a loss, `fled-decisive`) play it.

import { frac, raysCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_POINTS, WIN_TUNING, boardAt, heroOf, winPiece, type WinPlanner } from "./build.ts";

export const edge: WinPlanner = (m) => {
  const tear = frac(WIN_TUNING.tearAt, m.H);
  const hero = heroOf(m.winner);
  const out = boardAt(WIN_POINTS.edgeOut.x, WIN_POINTS.edgeOut.y);
  const cues: FxCue[] = [
    winPiece(m, WIN_BOARD, [tear]),
    { ...tunedBurst(m.i, "prismatic", WIN_BOARD, "area", tear, WIN_TUNING.tearLight), colors: m.look.colors },
    raysCue(m.D, "radiant", WIN_BOARD, tear),
    { kind: "ghost", from: hero, to: out, delayMs: tear, durationMs: Math.max(1, m.H - tear) },
    { ...tunedBurst(m.i, "sparkle", hero, "point", tear, WIN_TUNING.escapeTrail), colors: m.look.colors },
    { ...tunedBurst(m.i, "sparkle", out, "area", m.H, WIN_TUNING.escapeTrail), colors: m.look.colors },
    ...shakeCues(m.i, m.trauma, tear),
  ];
  return { cues, replaces: new Set(m.entry.events) };
};
