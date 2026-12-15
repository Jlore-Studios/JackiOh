// R7053000, S+ Alnilam (`supernova`): its controller loses. The star swells over their side through the
// hold, the board darkening around it, and at its end goes supernova: a white flash, a shockwave ring,
// embers raining and the hardest shake.

import { raysCue, ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_TUNING, heroOf, winPiece, type WinPlanner } from "./build.ts";

export const alnilam: WinPlanner = (m) => {
  const star = heroOf(m.loser);
  const cues: FxCue[] = [
    winPiece(m, star),
    { ...tunedBurst(m.i, "fire", star, "ring", m.H, WIN_TUNING.novaFlare), colors: m.look.colors },
    { ...tunedBurst(m.i, "ember", star, "area", m.H, WIN_TUNING.novaEmbers), colors: m.look.colors },
    ringCue(m.D, "fire", star, m.H),
    raysCue(m.D, "radiant", star, m.H),
    ...shakeCues(m.i, m.trauma, m.H),
  ];
  return { cues, replaces: new Set(m.entry.events) };
};
