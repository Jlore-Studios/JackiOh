// #6125, R6125000: a phone buzzes once as the viewer's own turn clock enters its last seconds, beside the
// alarm's beats (R439, R506), so a muted player still feels the rope coming. It reads only the clock readout
// the Clock already renders (CLAUDE.md rule 7), and the threshold is the alarm's own sharp phase.

import { useEffect, useRef } from "react";

import { CLOCK_ALARM_SHARP_FROM_MS } from "../audio/constants.ts";
import { COARSE_POINTER_QUERY } from "../breakpoints.ts";
import { sharedHaptics } from "./haptics.ts";

export type RopeMemory = { readonly buzzed: boolean };

export const ROPE_IDLE: RopeMemory = { buzzed: false };

export type RopeInput = { remainingMs: number | null; own: boolean };

/**
 * Whether this reading buzzes. A clock that is not the viewer's own, is absent or unparsable, or has moved back
 * above the threshold arms the buzz again (the alarm's `lastSecond` pattern); an expired one has nothing to warn of.
 */
export function planRopeBuzz(memory: RopeMemory, input: RopeInput): { memory: RopeMemory; buzz: boolean } {
  const { remainingMs, own } = input;
  if (!own || remainingMs === null || !Number.isFinite(remainingMs)) return { memory: ROPE_IDLE, buzz: false };
  if (remainingMs > CLOCK_ALARM_SHARP_FROM_MS) return { memory: ROPE_IDLE, buzz: false };
  if (remainingMs <= 0) return { memory, buzz: false };
  if (memory.buzzed) return { memory, buzz: false };
  return { memory: { buzzed: true }, buzz: true };
}

function touchDevice(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia(COARSE_POINTER_QUERY).matches;
}

/**
 * Buzz the `rope` moment once per turn. The memory is spent on a non-touch device too: the planner decides once,
 * and the touch check and the shared player's gates (the Vibration switch, reduced motion, `vibrate`) only gate the buzz.
 */
export function useRopeBuzz(remainingMs: number | null, own: boolean): void {
  const memory = useRef<RopeMemory>(ROPE_IDLE);
  useEffect(() => {
    try {
      const plan = planRopeBuzz(memory.current, { remainingMs, own });
      memory.current = plan.memory;
      if (plan.buzz && touchDevice()) sharedHaptics().moment("rope");
    } catch {
      // Haptics never interrupt the game.
    }
  }, [remainingMs, own]);
}
