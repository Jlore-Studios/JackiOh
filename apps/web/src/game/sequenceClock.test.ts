// R1563006: the prompt's sequence clock (Meditative+ #20 KY's Competition) counts each sequence from
// when this client first saw its first question, and forgets the sequence once no question of it is
// open, as the host's clock does (`MatchClock::sync_sequence`).

import { beforeEach, describe, expect, it } from "vitest";

import { KY_COMPETITION_SECONDS } from "@jackioh/engine/config";

import { SEQUENCE_WINDOW_MS, closeSequence, sequenceStartedAt } from "./sequenceClock.ts";

beforeEach(() => {
  closeSequence();
});

const T = 1_700_000_000_000;

/** The `useSequenceSecondsLeft` formula, from a window's start: the whole seconds it has left. */
function secondsLeft(started: number, now: number): number {
  return Math.max(0, Math.ceil((started + SEQUENCE_WINDOW_MS - now) / 1000));
}

describe("the prompt's sequence clock (R1563006)", () => {
  it("R1563006 a closed sequence is forgotten, so a later first question with the same id starts a fresh window", () => {
    expect(sequenceStartedAt("q1", 0, T)).toBe(T);
    closeSequence();
    const restarted = sequenceStartedAt("q1", 0, T + 300_000);
    expect(restarted).toBe(T + 300_000);
    expect(secondsLeft(restarted, T + 300_000)).toBe(KY_COMPETITION_SECONDS);
  });

  it("R1563006 a question first met mid-sequence with no window open begins a fresh one", () => {
    expect(sequenceStartedAt("q7", 3, T)).toBe(T);
    expect(secondsLeft(T, T)).toBe(KY_COMPETITION_SECONDS);
  });

  it("R1563006 the second question of one sequence keeps the first question's window", () => {
    expect(sequenceStartedAt("q1", 0, T)).toBe(T);
    expect(sequenceStartedAt("q2", 1, T + 10_000)).toBe(T);
  });
});
