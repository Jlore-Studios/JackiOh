// R9953001: the shape of a fight's intensity, on fights the real module played out.

import { describe, expect, it } from "vitest";

import type { BgFightView } from "@jackioh/run";
import type { PlayerView } from "@jackioh/shared";

import { closenessOf, intensityOf } from "./intensity.ts";
import { playbackOf } from "./playback.ts";
import { everyFight } from "./test/fixtures.ts";

type Curve = { views: number; closeness: number; curve: number[] };

const curveOf = (views: readonly PlayerView[]): Curve => ({ views: views.length, closeness: closenessOf(views), curve: intensityOf(views) });

function viewsOf(fight: BgFightView): readonly PlayerView[] {
  const playback = playbackOf(fight);
  return playback.kind === "steps" ? playback.views : [];
}

/** Every fight of a lobby that has a blow in it. */
const fights = everyFight()
  .map(({ fight }) => viewsOf(fight))
  .filter((views) => views.length > 1);

/** The one with the most of `measure`, which a lobby has whatever its cards are worth. */
const most = (measure: (one: Curve) => number): Curve => fights.map(curveOf).reduce((best, one) => (measure(one) > measure(best) ? one : best));

const long = most(({ views }) => views);
const close = most(({ closeness }) => closeness);
const rout = most(({ closeness }) => -closeness);

/** Three blows: a real fight's first boards, then how it ended. */
function threeBlows(): Curve {
  const views = fights.find(({ length }) => length > 4);
  if (views === undefined) throw new Error("every fight is short");
  return curveOf([...views.slice(0, 3), ...views.slice(-1)]);
}

/** Opens low, only climbs to one top inside the fight, only falls from it, and ends low. */
function holdsItsShape({ views, curve }: Curve): void {
  expect(curve).toHaveLength(views + 1);
  const top = Math.max(...curve);
  const from = curve.indexOf(top);
  const until = curve.lastIndexOf(top);
  expect(from).toBeGreaterThan(0);
  expect(until).toBeLessThan(views);
  for (let at = 1; at < curve.length; at += 1) {
    const step = (curve[at] ?? 0) - (curve[at - 1] ?? 0);
    if (at <= from) expect(step).toBeGreaterThan(0);
    else if (at <= until) expect(step).toBe(0);
    else expect(step).toBeLessThan(0);
  }
  expect(curve[0]).toBeLessThan(0.25);
  expect(curve.at(-1)).toBeLessThan(0.25);
  expect(top).toBeGreaterThanOrEqual(0.75);
  expect(top).toBeLessThanOrEqual(1);
}

describe("R9953001 how intense a fight is", () => {
  it.each([
    ["short", threeBlows()],
    ["long", long],
    ["close", close],
    ["one-sided", rout],
  ] as const)("R9953001 a %s fight opens low, is highest before its end and settles", (_, one) => {
    holdsItsShape(one);
  });

  it("R9953001 so does every fight of a lobby that has a blow in it", () => {
    expect(fights.length).toBeGreaterThan(20);
    for (const views of fights) holdsItsShape(curveOf(views));
  });

  it("R9953001 a long fight's top is late, and its last blow still lands", () => {
    const { views, curve } = long;
    const top = Math.max(...curve);
    expect(curve.lastIndexOf(top) / views).toBeGreaterThan(0.6);
    expect(curve[views - 1]).toBeGreaterThan(0.4);
  });

  it("R9953001 a close fight goes higher than a rout", () => {
    expect(Math.max(...close.curve)).toBeGreaterThan(Math.max(...rout.curve) + 0.1);
  });

  it("R9953001 a fight with nothing in it is calm", () => {
    expect(intensityOf([])).toEqual([expect.any(Number)]);
    expect(closenessOf([])).toBe(0);
  });
});
