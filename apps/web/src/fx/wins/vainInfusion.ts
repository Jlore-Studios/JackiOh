// R7053000, VG #191 Vain Crystal (`vainInfusion`): its controller pours the last of their life into it. The board
// darkens, motes of life rise from the losing hero one after another along a siphon into a crystal over the
// board, and the crystal flares as the last one lands.

import { frac, ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_TUNING, heroOf, marksOver, winPiece, type WinPlanner } from "./build.ts";

/** The motes' first and last, as shares of the hold. */
const MOTES_FROM = 0.15;
const MOTES_TO = 0.7;

export const vainInfusion: WinPlanner = (m) => {
  const motes = marksOver(WIN_TUNING.motes, m.H, MOTES_FROM, MOTES_TO);
  const flare = frac(WIN_TUNING.crystalAt, m.H);
  const hero = heroOf(m.loser);
  const cues: FxCue[] = [winPiece(m, WIN_BOARD, motes)];
  for (const at of motes) {
    cues.push({ ...tunedBurst(m.i, "sparkle", hero, "point", at, WIN_TUNING.moteSpark), colors: m.look.colors });
  }
  cues.push(
    { ...tunedBurst(m.i, "holy", WIN_BOARD, "ring", flare, WIN_TUNING.crystalFlare), colors: m.look.colors },
    ringCue(m.D, "sparkle", WIN_BOARD, flare),
    ...shakeCues(m.i, m.trauma, flare),
  );
  return { cues, replaces: new Set(m.entry.events) };
};
