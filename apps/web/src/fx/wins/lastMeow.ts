// R7053000, FvH #82 The Last Meow (`lastMeow`): its caster loses. Dusk falls, paw prints cross the board
// one after another, and the last Felinor's ghost rises over the losing side's hero and fades into the
// light, softly, then a last ring.

import { ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_POINTS, WIN_TUNING, boardAt, heroOf, marksOver, winPiece, type WinPlanner } from "./build.ts";

/** The paw prints' first and last step, as shares of the hold. */
const PAWS_FROM = 0.1;
const PAWS_TO = 0.7;

export const lastMeow: WinPlanner = (m) => {
  const paws = marksOver(WIN_TUNING.paws, m.H, PAWS_FROM, PAWS_TO);
  const hero = heroOf(m.loser);
  const cues: FxCue[] = [winPiece(m, hero, paws)];
  paws.forEach((at, k) => {
    const x = (k + 1) / (WIN_TUNING.paws + 1);
    const y = WIN_POINTS.pawRows[k % WIN_POINTS.pawRows.length] ?? WIN_POINTS.pawRows[0];
    cues.push({ ...tunedBurst(m.i, "dust", boardAt(x, y), "point", at, WIN_TUNING.pawDust), colors: m.look.colors });
  });
  cues.push(
    { ...tunedBurst(m.i, "sparkle", hero, "area", m.H, WIN_TUNING.wispLight), colors: m.look.colors },
    ringCue(m.D, "sparkle", hero, m.H),
    ...shakeCues(m.i, m.trauma, m.H),
  );
  return { cues, replaces: new Set(m.entry.events) };
};
