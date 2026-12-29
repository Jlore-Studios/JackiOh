// The time of a fight's steps (R9952000), over the fights of a lobby of bots on the real module, and one longer than
// any lobby has: two full boards of Units that barely hurt each other.

import { describe, expect, it } from "vitest";

import { practiceConstants } from "../../wasm/index.ts";
import { PACE_QUICK_LEAST, PACE_QUICK_MS, PACE_SLOW_MS } from "../config.ts";
import { bgConstants } from "../content.ts";
import { intensityOf } from "../intensity.ts";
import { playbackEnds, playbackOf } from "../playback.ts";
import { everyFight, fightFrom } from "../test/fixtures.ts";
import { momentsOf } from "./moments.ts";
import { calmOf, paceOf } from "./pace.ts";

const { BG_PLAYBACK_LEAD_MS: LEAD = 0, BG_PLAYBACK_ATTACK_MS: ATTACK = 0 } = practiceConstants() as unknown as Record<string, number>;
const total = (plan: readonly number[]): number => plan.reduce((sum, ms) => sum + ms, 0);

const wall = { units: [1, 2, 3, 4, 5].map((lane) => ({ card: "core-008", lane, stats: { attack: 1, health: 8 } })) };

/** Every fight the bots had and the long one, with the time the host's clock has for each (R9262005), shortest first. */
const PACED = [...everyFight().map(({ fight }) => fight), fightFrom({ seed: "long", p1: wall, p2: wall })]
  .flatMap((fight) => {
    const playback = playbackOf(fight);
    if (playback.kind !== "steps") return [];
    const { views } = playback;
    const clock = Math.min(bgConstants().combatSecondsMax * 1000, LEAD + ATTACK * (fight.result.attacks + fight.result.others));
    const given = playbackEnds(0, clock);
    const moments = momentsOf(views);
    return [{ given, moments, plan: paceOf({ curve: intensityOf(views), moments, given, speed: 1 }) }];
  })
  .sort((one, other) => one.plan.length - other.plan.length);

const usual = PACED[Math.floor(PACED.length / 2)];
const longest = PACED.at(-1);
const short = PACED.find(({ plan }) => plan.length >= 4);

describe("a fight's pace", () => {
  it("R9952000 the first and the last step are the slowest in a short, a usual and the longest fight, inside its time", () => {
    if (short === undefined || usual === undefined || longest === undefined) throw new Error("no fights");
    expect(short.plan.length).toBeLessThan(usual.plan.length);
    expect(longest.plan.length).toBeGreaterThan(30);
    for (const { plan, given } of [short, usual, longest]) {
      const middle = plan.slice(1, -1);
      expect(plan[0]).toBeGreaterThan(Math.min(...middle));
      expect(plan.at(-1)).toBeGreaterThan(Math.min(...middle));
      expect(total(middle) / middle.length).toBeLessThan(Math.min(plan[0] ?? 0, plan.at(-1) ?? 0));
      expect(total(plan)).toBeLessThanOrEqual(given + 1);
    }
  });

  it("R9952000 no step of any fight is slower than its first and its last, and each fits its time", () => {
    for (const { plan, given } of PACED) {
      const most = Math.max(...plan);
      expect(plan[0]).toBeCloseTo(most, 6);
      expect(plan.at(-1)).toBeCloseTo(most, 6);
      expect(total(plan)).toBeLessThanOrEqual(given + 1);
    }
  });

  it("R9952000 only a long fight's middle is quicker than its pace, and its ends stay slow", () => {
    if (short === undefined || longest === undefined) throw new Error("no fights");
    expect(short.plan[0]).toBe(PACE_SLOW_MS);
    expect(Math.min(...short.plan)).toBeGreaterThanOrEqual(PACE_QUICK_MS - 1);
    expect(Math.min(...longest.plan)).toBeLessThan(PACE_QUICK_MS);
    expect(Math.min(...longest.plan)).toBeGreaterThanOrEqual(PACE_QUICK_LEAST * PACE_SLOW_MS * 0.9);
    expect(longest.plan[0]).toBeGreaterThan(PACE_SLOW_MS * 0.9);
  });

  it("R9952000 it follows the music's number: the more intense a step, the quicker, up to the top and down again", () => {
    const curve = [0.1, 0.3, 0.6, 1, 1, 0.8, 0.5, 0.5];
    const calm = calmOf(curve, 7);
    expect(calm[0]).toBe(1);
    expect(calm.at(-1)).toBe(1);
    expect(calm.slice(1, 4)).toEqual([...calm.slice(1, 4)].sort((a, b) => b - a));
    expect(calm[3]).toBe(0);
    expect(calm[5]).toBeGreaterThan(calm[4] ?? 1);
  });

  it("R9952000 a step in which a Starship launches is held", () => {
    const curve = Array.from({ length: 10 }, () => 1);
    const none = curve.map(() => []);
    const ship = none.map((_, at) => (at === 4 ? [{ kind: "starship" as const, by: "p1" as const, zone: { row: "backrow" as const, lane: 1 } }] : []));
    const given = 13_000;
    const [quiet, launched] = [none, ship].map((moments) => paceOf({ curve, moments, given, speed: 1 }));
    expect(launched?.[4]).toBeGreaterThan(quiet?.[4] ?? 0);
    expect(total(launched ?? [])).toBeLessThanOrEqual(given + 1);
  });

  it("R9952000 the effects speed shortens every step", () => {
    if (usual === undefined) throw new Error("no fights");
    const curve = usual.plan.map(() => 0.5);
    const [once, twice] = [1, 2].map((speed) => paceOf({ curve, moments: usual.moments, given: 1e6, speed }));
    once?.forEach((ms, at) => {
      expect(twice?.[at]).toBeLessThan(ms);
    });
  });
});
