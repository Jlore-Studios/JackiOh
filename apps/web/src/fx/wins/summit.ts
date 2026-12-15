// R7053000, M #8 Reach the Summit (`summitStar`): a peak rises out of the dark over the board, the summit
// star climbs it over the hold and flares at the top, its sparks falling down the slopes, and the light
// rays out from the peak as the board shakes.

import { frac, raysCue, ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_POINTS, WIN_TUNING, boardAt, winPiece, type WinPlanner } from "./build.ts";

export const summit: WinPlanner = (m) => {
  const top = frac(WIN_TUNING.summitAt, m.H);
  const peak = boardAt(WIN_POINTS.summitPeak.x, WIN_POINTS.summitPeak.y);
  const foot = boardAt(WIN_POINTS.summitFoot.x, WIN_POINTS.summitFoot.y);
  const cues: FxCue[] = [
    winPiece(m, WIN_BOARD, [top]),
    { ...tunedBurst(m.i, "dust", foot, "area", 0, WIN_TUNING.summitDust), colors: m.look.colors },
    { ...tunedBurst(m.i, "star", peak, "ring", top, WIN_TUNING.summitSparks), colors: m.look.colors },
    ringCue(m.D, "holy", peak, top),
    raysCue(m.D, "victory", peak, top),
    ...shakeCues(m.i, m.trauma, m.H),
  ];
  return { cues, replaces: new Set(m.entry.events) };
};
