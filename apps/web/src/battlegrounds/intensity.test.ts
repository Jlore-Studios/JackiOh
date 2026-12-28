// R9953001: the shape of a fight's intensity, on fights the real module played out.

import { describe, expect, it } from "vitest";

import type { BgFightView } from "@jackioh/run";

import { closenessOf, intensityOf } from "./intensity.ts";
import { playbackOf } from "./playback.ts";
import { everyFight } from "./test/fixtures.ts";

type Curve = { views: number; closeness: number; curve: number[] };

function curveOf(fight: BgFightView): Curve | null {
  const playback = playbackOf(fight);
  if (playback.kind !== "steps") return null;
  return { views: playback.views.length, closeness: closenessOf(playback.views), curve: intensityOf(playback.views) };
}

const curves = everyFight()
  .map(({ fight }) => curveOf(fight))
  .filter((one) => one !== null);

/** Three blows. */
const isShort = ({ views }: Curve): boolean => views === 4;
const longest = Math.max(...curves.map(({ views }) => views));
const isClose = ({ closeness }: Curve): boolean => closeness > 0.85;
const isRout = ({ closeness }: Curve): boolean => closeness < 0.3;

function first(what: string, wanted: (one: Curve) => boolean): Curve {
  const found = curves.find(wanted);
  if (found === undefined) throw new Error(`the lobby has no ${what} fight`);
  return found;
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
    ["short", isShort],
    ["long", ({ views }: Curve) => views === longest],
    ["close", isClose],
    ["one-sided", isRout],
  ] as const)("R9953001 a %s fight opens low, is highest before its end and settles", (what, wanted) => {
    holdsItsShape(first(what, wanted));
  });

  it("R9953001 so does every fight of a lobby that has a blow in it", () => {
    const fought = curves.filter(({ views }) => views > 1);
    expect(fought.length).toBeGreaterThan(20);
    for (const one of fought) holdsItsShape(one);
  });

  it("R9953001 a long fight's top is late, and its last blow still lands", () => {
    const { views, curve } = first("long", (one) => one.views === longest);
    const top = Math.max(...curve);
    expect(curve.lastIndexOf(top) / views).toBeGreaterThan(0.6);
    expect(curve[views - 1]).toBeGreaterThan(0.4);
  });

  it("R9953001 a close fight goes higher than a rout", () => {
    const close = first("close", isClose);
    const rout = first("one-sided", isRout);
    expect(Math.max(...close.curve)).toBeGreaterThan(Math.max(...rout.curve) + 0.1);
  });

  it("R9953001 a fight with nothing in it is calm", () => {
    expect(intensityOf([])).toEqual([expect.any(Number)]);
    expect(closenessOf([])).toBe(0);
  });
});
