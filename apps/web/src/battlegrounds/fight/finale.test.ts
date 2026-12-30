// The damage as the board tells it (R9952001): its stars, its order and its time.

import { describe, expect, it } from "vitest";

import type { BgFightView } from "@jackioh/run";
import type { PlayerView } from "@jackioh/shared";

import { FINALE_MS } from "../config.ts";
import { playbackOf } from "../playback.ts";
import { everyFight, fightFrom } from "../test/fixtures.ts";
import { beatsOf, endingOf, marksOf, sideOfPlayer, starsOf } from "./finale.ts";

const lastOf = (fight: BgFightView): PlayerView => {
  const playback = playbackOf(fight);
  const last = playback.kind === "steps" ? playback.views.at(-1) : undefined;
  if (last === undefined) throw new Error("not played");
  return last;
};
const WON = everyFight().filter(({ fight }) => fight.parts !== undefined && fight.result.winner !== "draw");
const DECIDED = WON.filter(({ fight }) => fight.parts?.left !== undefined);
const LONG = 60_000;

describe("the damage told on the board", () => {
  it("R9952001 the stars that count add up to the damage, with a cap and with a Starship among the survivors", () => {
    let [capped, ships] = [0, 0];
    for (const { fight } of DECIDED) {
      const last = lastOf(fight);
      const marks = marksOf(fight, last);
      expect(marks.map(({ tier }) => tier)).toEqual([fight.parts?.tier, ...(fight.parts?.survivors ?? [])]);
      const stars = starsOf(marks, fight.damage);
      expect(stars.filter(({ spent }) => !spent)).toHaveLength(fight.damage);
      expect(stars.some(({ spent }) => spent)).toBe(marks.reduce((sum, { tier }) => sum + tier, 0) > fight.damage);
      marks.forEach(({ tier }, at) => {
        expect(stars.filter(({ mark }) => mark === at)).toHaveLength(tier);
      });
      if (stars.some(({ spent }) => spent)) {
        expect(fight.parts?.cap).toBe(fight.damage);
        capped += 1;
      }
      ships += marks.filter(({ zone }) => zone?.row === "backrow").length;
    }
    expect(capped).toBeGreaterThan(0);
    expect(ships).toBeGreaterThan(0);
  });

  it("R9952001 each survivor's stars stand where the board has it", () => {
    for (const { fight } of DECIDED) {
      const last = lastOf(fight);
      const { winner } = fight.result;
      if (winner === "draw") continue;
      const side = last[sideOfPlayer(last, winner)];
      const cards = marksOf(fight, last).flatMap(({ zone }) => {
        if (zone === undefined) return [];
        const slot = side[zone.row][zone.lane - 1];
        const unit = slot === null || slot === undefined ? undefined : "faceDown" in slot ? (slot.faceDown ? undefined : slot.unit) : slot;
        return [unit?.defId];
      });
      expect(cards).toEqual(fight.result.survivors[winner].map(({ card }) => card));
    }
  });

  it("R10317003 nothing adds up against a ghost, and its words come at once", () => {
    const ghosts = WON.filter(({ fight }) => fight.parts?.left === undefined);
    expect(ghosts.length).toBeGreaterThan(0);
    for (const { fight } of ghosts) {
      expect(fight.foe.ghost).toBe(true);
      expect(marksOf(fight, lastOf(fight))).toEqual([]);
    }
    const told = (ending: "ghost" | "tie") => beatsOf({ ending, marks: 0, stars: [] }, LONG, 1);
    expect(told("ghost")).toEqual(told("tie"));
  });

  it("R9952001 a tie, a ghost, a hit and a knock-out are told apart", () => {
    const won = { result: { winner: "p1" } } as BgFightView;
    expect(endingOf({ result: { ...won.result, winner: "draw" } }, undefined)).toBe("tie");
    expect(endingOf(won, undefined)).toBe("ghost");
    expect(endingOf(won, { health: 3, armor: 0 })).toBe("hit");
    expect(endingOf(won, { health: 0, armor: 0 })).toBe("out");
    expect(endingOf(won, { health: -4, armor: 0 })).toBe("out");
  });

  it("R9952001 its parts come in order: the stars, the count, the cap, the blow, the words", () => {
    const marks = [5, 6, 6].map((tier) => ({ tier }));
    const stars = starsOf(marks, 15);
    const beats = beatsOf({ ending: "hit", marks: marks.length, stars }, LONG, 1);
    const lands = (star: number): number => beats.gather + beats.fly + star * beats.star;
    const order = [beats.marks, beats.gather, lands(0), lands(14), beats.cap ?? 0, beats.draw, beats.throw, beats.hit, beats.done];
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    expect(beats.draw).toBeGreaterThanOrEqual((beats.cap ?? 0) + FINALE_MS.cap);
    expect(beatsOf({ ending: "hit", marks: 1, stars: starsOf([{ tier: 2 }], 2) }, LONG, 1).cap).toBeNull();
  });

  it("R9952001 all of it fits the time it is given and follows the effects speed", () => {
    const told = { ending: "out" as const, marks: 6, stars: starsOf(Array.from({ length: 6 }, () => ({ tier: 6 })), 15) };
    const whole = beatsOf(told, LONG, 1);
    expect(beatsOf(told, LONG, 2).done).toBeCloseTo(whole.done / 2, 0);
    expect(beatsOf(told, 1200, 1).done).toBeCloseTo(1200);
    expect(beatsOf(told, 1200, 1).hit).toBeLessThan(1200);
    expect(beatsOf(told, -5, 1).done).toBe(0);
    expect(beatsOf({ ...told, ending: "hit" }, LONG, 1).done).toBeLessThan(whole.done);
  });

  it("R9952001 a tie has no stars and is over soon", () => {
    const wall = { units: [{ card: "core-008", lane: 1, stats: { attack: 5, health: 5 } }] };
    const fight = fightFrom({ seed: "even", p1: wall, p2: wall });
    expect(fight.result.winner).toBe("draw");
    expect(marksOf(fight, lastOf(fight))).toEqual([]);
    expect(beatsOf({ ending: "tie", marks: 0, stars: [] }, LONG, 1).done).toBeLessThan(1500);
  });
});
