// R7053000, S++ #39 Coda Aeterna (`finalChord`): over the emptied field a staff sweeps in, the notes of
// the final chord light on it one after another, and a fermata holds over the board as the chord sounds
// in a flash of light.

import { frac, raysCue, ringCue, shakeCues, tunedBurst } from "../build.ts";
import type { FxCue } from "../types.ts";
import { WIN_BOARD, WIN_POINTS, WIN_TUNING, boardAt, marksOver, winPiece, type WinPlanner } from "./build.ts";

/** The notes' first and last, as shares of the hold. */
const NOTES_FROM = 0.25;
const NOTES_TO = 0.7;

export const coda: WinPlanner = (m) => {
  const notes = marksOver(WIN_TUNING.notes, m.H, NOTES_FROM, NOTES_TO);
  const fermata = frac(WIN_TUNING.fermataAt, m.H);
  const cues: FxCue[] = [winPiece(m, WIN_BOARD, notes)];
  notes.forEach((at, k) => {
    const x = (k + 1) / (WIN_TUNING.notes + 1);
    cues.push({ ...tunedBurst(m.i, "star", boardAt(x, WIN_POINTS.staffRow), "point", at, WIN_TUNING.noteSpark), colors: m.look.colors });
  });
  cues.push(
    { ...tunedBurst(m.i, "holy", WIN_BOARD, "ring", fermata, WIN_TUNING.chordFlash), colors: m.look.colors },
    ringCue(m.D, "holy", WIN_BOARD, fermata),
    raysCue(m.D, "holy", WIN_BOARD, fermata),
    ...shakeCues(m.i, m.trauma, fermata),
  );
  return { cues, replaces: new Set(m.entry.events) };
};
