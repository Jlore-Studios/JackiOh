// R7053000, IA #216.1 Singularity (`eventCollapse`): the countdown ends and a black disk opens in the
// board's middle, its accretion ring turning; every card the board shows is drawn into it as a ghost (a
// face-down card as a card of its zone, never its face, R202), and the board collapses into the event
// horizon in a flash and the hardest shake.

import { raysCue, ringCue, shakeCues, tid, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_TUNING, boardCards, faceDownZones, winPiece, type WinPlanner } from "./build.ts";

export const singularity: WinPlanner = (m) => {
  const drawn = [...boardCards(m.view), ...faceDownZones(m.view)].slice(0, WIN_TUNING.horizonPullMax);
  const cues: FxCue[] = [winPiece(m, WIN_BOARD, drawn.map((_, k) => Math.round(((k + 1) * m.H) / (drawn.length + 1))))];
  drawn.forEach((card, k) => {
    const at = Math.round((k * m.H) / (drawn.length + 1));
    cues.push(
      { kind: "ghost", from: tid(card), to: WIN_BOARD, delayMs: at, durationMs: Math.max(1, m.H - at), spin: true },
      { ...tunedBurst(m.i, "void", tid(card), "point", at, WIN_TUNING.horizonDust), colors: m.look.colors },
    );
  });
  cues.push(
    { ...tunedBurst(m.i, "void", WIN_BOARD, "ring", m.H, WIN_TUNING.horizonFlash), colors: m.look.colors },
    ringCue(m.D, "void", WIN_BOARD, m.H),
    raysCue(m.D, "mythic", WIN_BOARD, m.H),
    ...shakeCues(m.i, m.trauma, m.H),
  );
  return { cues, replaces: new Set(m.entry.events) };
};
