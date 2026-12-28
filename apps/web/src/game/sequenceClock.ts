// R1563006: Meditative+ #20 KY's Competition's sequence clock, as the prompt shows it. A sequence has
// `KY_COMPETITION_SECONDS` from its first question; then its host answers Stop. The host decides that:
// the server's match clock online and the practice session's machine in practice, both from
// `crates/shared/src/host/clock.rs`; nothing here answers. The prompt only shows the seconds left, counted
// from the moment this client first saw the sequence's first question, and forgotten once no question of
// the sequence is open, as the host's clock forgets it.

import { useEffect } from "react";

import { KY_COMPETITION_SECONDS } from "@jackioh/engine/config";

import { useVisibleNow } from "./visibleNow.ts";

export const SEQUENCE_WINDOW_MS = KY_COMPETITION_SECONDS * 1000;

/** The sequence this client has seen begin: its first question's id and when it was first seen. */
let open: { first: string; at: number } | null = null;

/** How often the readout repaints; not a SPEC value. */
const SEQUENCE_TICK_MS = 1_000;

/** R1563006: forget the open sequence, as the host's clock does when no sequence question is open. */
export function closeSequence(): void {
  open = null;
}

/**
 * When the open sequence began, in `now`'s terms: a later question keeps the one it is part of, or
 * begins one if this client came in mid-sequence.
 */
export function sequenceStartedAt(choiceId: string, streak: number, now: number): number {
  if (open === null || (streak === 0 && open.first !== choiceId)) open = { first: choiceId, at: now };
  return open.at;
}

/** The open sequence's start when `choiceId` at `streak` belongs to it, read and recorded nowhere; null when it would begin a new one. */
function openStartFor(choiceId: string, streak: number): number | null {
  return open === null || (streak === 0 && open.first !== choiceId) ? null : open.at;
}

/**
 * The whole seconds the open sequence has left, ticking while a question is shown. R6516000: it only shows
 * the seconds (the host decides when time is up), so a hidden tab draws nothing and showing the tab draws
 * the caught-up seconds. The start is recorded in an effect with the clock itself, not from the paused
 * readout's `now`: a question first seen in a hidden tab must not begin its window at a time the tab drew
 * long ago. A question that would begin a sequence reads a whole window until then.
 */
export function useSequenceSecondsLeft(choiceId: string | undefined, streak: number | undefined): number | null {
  const showing = choiceId !== undefined && streak !== undefined;
  const shown = useVisibleNow(SEQUENCE_TICK_MS, showing);
  useEffect(() => {
    if (choiceId !== undefined && streak !== undefined) sequenceStartedAt(choiceId, streak, Date.now());
  }, [choiceId, streak]);
  if (choiceId === undefined || streak === undefined) return null;
  const start = openStartFor(choiceId, streak) ?? shown;
  const left = start + SEQUENCE_WINDOW_MS - Math.max(shown, start);
  return Math.max(0, Math.ceil(left / 1000));
}
