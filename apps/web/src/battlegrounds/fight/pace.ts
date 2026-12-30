// How long each step of a fight lasts (#9952, R9952000): slow while both boards are read, quicker the more intense the
// fight is, slow again for its last blows. The intensity is the music's own number (`intensity.ts`), so the two agree.
//
// In: that number for each view, what happens in it, the time there is and the player's effects speed.
// Out: a time for each view in ms, no more than there is in all. The first and the last are the longest.

import { scaleForSpeed } from "../../game/animations.ts";
import { COMBAT_STILL_MS, PACE_QUICK_LEAST, PACE_QUICK_MS, PACE_SLOW_MS } from "../config.ts";
import type { Moment, MomentKind } from "./moments.ts";

/** How calm a step with such a moment in it is at least, so there is time to see what happened. */
const HELD: Readonly<Record<MomentKind, number>> = { starship: 0.8, changed: 0.7, trap: 0.55, charge: 0.45, back: 0.45, freed: 0.45, reborn: 0.3, shield: 0.15, blocked: 0.15 };
/** How much of the calm to come a step before the last blows takes on. */
const LEAD_IN = 0.4;
/** How sharply a longer fight's ends stand apart from its middle, tried in turn. */
const SHARPNESS = [1, 1.5, 2, 3, 4, 6, 10, 20, 50] as const;

const sum = (all: readonly number[]): number => all.reduce((total, one) => total + one, 0);

/** 1 for a step to be shown slowest, 0 at the fight's height. */
export function calmOf(curve: readonly number[], steps: number): number[] {
  const last = steps - 1;
  const shown = curve.slice(0, steps);
  const top = Math.max(...shown);
  const [up, down] = [shown.indexOf(top), shown.lastIndexOf(top)];
  const share = (at: number, from: number): number => {
    const [now, end] = [shown[at] ?? top, shown[from] ?? top];
    return top === end ? 0 : (top - now) / (top - end);
  };
  const calm = shown.map((_, at) => (at === 0 || at === last ? 1 : at < up ? share(at, 0) : at <= down ? 0 : share(at, last)));
  return calm.map((own, at) => (at < up || at === last ? own : Math.max(own, LEAD_IN * (calm[at + 1] ?? 0))));
}

type PaceOptions = { curve: readonly number[]; moments: readonly (readonly Moment[])[]; given: number; speed: number; still?: boolean };

export function paceOf({ curve, moments, given, speed, still = false }: PaceOptions): number[] {
  const steps = moments.length;
  if (steps === 0) return [];
  if (still) return moments.map(() => Math.min(scaleForSpeed(COMBAT_STILL_MS, speed), given / steps));
  const [slow, quick] = [scaleForSpeed(PACE_SLOW_MS, speed), scaleForSpeed(PACE_QUICK_MS, speed)];
  const calm = calmOf(curve, steps);
  const held = moments.map((all) => Math.max(0, ...all.map(({ kind }) => HELD[kind])));
  let plan: number[] = [];
  // The middle is a pace to follow where any shape allows that, and only then a quicker one.
  for (const floor of [quick, PACE_QUICK_LEAST * slow]) {
    for (const sharp of SHARPNESS) {
      const shape = calm.map((one, at) => Math.max(one ** sharp, held[at] ?? 0));
      const slowed = sum(shape);
      const asked = steps > slowed ? (given - slow * slowed) / (steps - slowed) : quick;
      const middle = Math.min(quick, Math.max(floor, asked));
      plan = shape.map((one) => middle + (slow - middle) * one);
      if (sum(plan) <= given + 1) return plan;
    }
  }
  const over = Math.min(1, given / sum(plan));
  return plan.map((ms) => ms * over);
}
