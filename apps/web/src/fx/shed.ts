// R3351000: the living game's shared shed level (issue #3351, part of #3330), shed on every
// viewport (R3606000). The moving faces, tile auras, backdrops, particles, tilt and the looping card
// decorations draw from per-layer budgets that scale with the particle caps — the faces from the motion
// slots (COSMETIC_FOIL_ANIMATED_MAX, 6, on every viewport), tile and aura motes from auraBudget and
// tileMoteBudget against the particle cap (capacityFor), tilt holding one claim, the decorations from
// their own loop budget (MOTION_LOOP_MAX, R5389000) — and past the budget (PHONE_MOTION_BUDGET, 6, on a
// phone) or on a slow window the director sheds in the ruled order. R5390000: the looping decorations
// first (to MOTION_LOOP_SHED_MAX, then to none), then motes, then far auras, then the moving faces
// furthest from the pointer — and never a set piece's main beats. The director publishes its stage
// here, on a quiet board's steady-state windows too; the aura layers, the motion slots and the backdrops read it.
// Presentation only (CLAUDE.md rule 7): frame times and the pointer, never game state.

import { MOTION_LOOP_MAX, MOTION_LOOP_SHED_MAX } from "../cards/constants.ts";

/** R5390000: the page root's attribute that carries the stage, for the busy-board probe (e2e spec 50) to read. */
export const SHED_MARK = "data-fx-shed";

/** The shed stages (R5390000): full, looping decorations capped, looping decorations still, motes, far auras, faces. */
export const SHED_FULL = 0;
export const SHED_LOOPS = 1;
export const SHED_STILL = 2;
export const SHED_MOTES = 3;
export const SHED_AURAS = 4;
export const SHED_FACES = 5;
/** The deepest stage: every shed scale bottoms out here. */
export const SHED_MAX = 5;

let level = SHED_FULL;
let pointer: { x: number; y: number } | null = null;
const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of [...listeners]) listener();
}

export function subscribeShed(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** R5390000: the stage the director has shed to: 0 full, 1 loops capped, 2 loops still, 3 motes, 4 far auras, 5 faces. */
export function shedLevel(): number {
  return level;
}

/** R3351000: the director's stage after a slow or a healthy window; clamped to 0..SHED_MAX. */
export function setShedLevel(next: number): void {
  const clamped = Math.min(SHED_MAX, Math.max(SHED_FULL, Math.floor(next)));
  if (clamped === level) return;
  level = clamped;
  if (typeof document !== "undefined") document.documentElement.setAttribute(SHED_MARK, String(level));
  notify();
}

/** R3351000: the motes stage halves mote emission; every earlier stage emits whole. */
export function shedEmissionScale(at: number = level): number {
  return at >= SHED_MOTES ? 0.5 : 1;
}

/** R3351000: the far auras stage halves aura intensity; every earlier stage draws whole. */
export function shedAuraScale(at: number = level): number {
  return at >= SHED_AURAS ? 0.5 : 1;
}

/** R3351000: the faces stage stills the moving faces past the pointer's own. */
export function shedStillsFaces(at: number = level): boolean {
  return at >= SHED_FACES;
}

/**
 * R8601000: the loops stage stills the board backdrop's particles; every earlier stage drifts.
 * The backdrop is not in the loop budget (it draws no claim), but it sheds with the loops it
 * resembles, the first shed past full, and resumes when the stage recovers to full.
 */
export function shedStillsBackdrop(at: number = level): boolean {
  return at >= SHED_LOOPS;
}

/**
 * R5390000: the most looping decorations (motionSlots.ts's second limit) that run at the stage: all
 * `MOTION_LOOP_MAX` at full, `MOTION_LOOP_SHED_MAX` at the loops stage, none from the still stage on.
 */
export function shedLoopBudget(at: number = level): number {
  if (at >= SHED_STILL) return 0;
  return at >= SHED_LOOPS ? MOTION_LOOP_SHED_MAX : MOTION_LOOP_MAX;
}

/** R3351000: where the pointer was last seen, in page pixels (as getBoundingClientRect reads); null while none is known. */
export function shedPointer(): { x: number; y: number } | null {
  return pointer;
}

/** R3351000: the effects layer feeds every pointer move here, or null when it unmounts. */
export function setShedPointer(next: { x: number; y: number } | null): void {
  if (next === null && pointer === null) return;
  if (next !== null && pointer !== null && next.x === pointer.x && next.y === pointer.y) return;
  pointer = next;
  notify();
}

/** Test seam: drops the stage, the pointer and every listener. */
export function resetShedForTests(): void {
  level = SHED_FULL;
  pointer = null;
  listeners.clear();
  if (typeof document !== "undefined") document.documentElement.removeAttribute(SHED_MARK);
}
