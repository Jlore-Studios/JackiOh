// R7053000, S+ #79 A Glimpse into the Endless Sea (`endlessTide`): the countdown runs out and the tide
// rises from the bottom of the board, spraying over each lane in turn, until its crest breaks over the
// whole field and swallows it.

import { ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_TUNING, boardAt, marksOver, winPiece, type WinPlanner } from "./build.ts";

/** The lanes' spray, as shares of the hold, from the first lane's to the last's. */
const SPRAY_FROM = 0.3;
const SPRAY_TO = 0.75;

export const tide: WinPlanner = (m) => {
  const sprays = marksOver(WIN_TUNING.tideLanes, m.H, SPRAY_FROM, SPRAY_TO);
  const cues: FxCue[] = [winPiece(m, WIN_BOARD, sprays)];
  sprays.forEach((at, k) => {
    const x = (k + 1) / (WIN_TUNING.tideLanes + 1);
    const y = 1 - (k + 1) / (WIN_TUNING.tideLanes + 2);
    cues.push({ ...tunedBurst(m.i, "frost", boardAt(x, y), "point", at, WIN_TUNING.tideSpray), colors: m.look.colors });
  });
  cues.push(
    { ...tunedBurst(m.i, "frost", WIN_BOARD, "area", m.H, WIN_TUNING.tideCrest), colors: m.look.colors },
    ringCue(m.D, "frost", WIN_BOARD, m.H),
    ...shakeCues(m.i, m.trauma, m.H),
  );
  return { cues, replaces: new Set(m.entry.events) };
};
