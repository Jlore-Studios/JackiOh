// R9961000: the homescreen's Battlegrounds hand, dealt from the module's own Units.

import { describe, expect, it } from "vitest";

import { FAN_FACES, FAN_RADIANT_AT } from "../routes/landingFan.ts";
import { seeded } from "../test/random.ts";
import { bgContent, bgEntry } from "./content.ts";
import { bgFanFace, bgFanPool, dealBgFan, drawsFullArt, fitsTheBgFan, rotateBgFan, type BgFanCard } from "./landingFan.ts";

const SEEDS = Array.from({ length: 30 }, (_, n) => n + 1);
const tier = (id: string): number => bgEntry(id)?.entry.tier ?? 0;
const tiersOf = (hand: readonly BgFanCard[]): number[] => hand.map(({ id }) => tier(id));

function expectDealable(id: string): void {
  const unit = bgContent().units[id];
  expect(unit, `${id} is a Unit`).toBeDefined();
  expect(unit?.token, `${id} is no token`).not.toBe(true);
  expect(drawsFullArt(unit?.def ?? ""), `${id} draws no full art`).toBe(false);
  expect(fitsTheBgFan(id), `${id} prints whole`).toBe(true);
}

describe("R9961000 the Battlegrounds hand", () => {
  it("R9961000 a deal is four Units of four tiers, one Radiant, no token, each printing whole", () => {
    for (const seed of SEEDS) {
      const hand = dealBgFan(seeded(seed));
      expect(hand).toHaveLength(FAN_FACES);
      expect(new Set(tiersOf(hand)).size).toBe(FAN_FACES);
      expect(hand.map(({ radiant }) => radiant)).toEqual(hand.map((_, at) => at === FAN_RADIANT_AT));
      for (const { id, radiant } of hand) {
        expectDealable(id);
        expect(bgFanFace({ id, radiant }).tier).toBe(tier(id));
      }
    }
  });

  it("R9961000 every tier has a second Unit that fits, so a swap always has one", () => {
    const fitting = bgFanPool().filter(fitsTheBgFan);
    for (const wanted of new Set(bgFanPool().map(tier))) {
      expect(fitting.filter((id) => tier(id) === wanted).length, `tier ${String(wanted)}`).toBeGreaterThan(1);
    }
  });

  it("R9961000 a swap keeps the tier and the Radiant slot and repeats no card", () => {
    const random = seeded(7);
    let hand: readonly BgFanCard[] = dealBgFan(random);
    for (let at = 0; at < 4 * FAN_FACES; at += 1) {
      const next = rotateBgFan(hand, at, random);
      const slot = at % FAN_FACES;
      expect(tiersOf(next)).toEqual(tiersOf(hand));
      expect(next.map(({ radiant }) => radiant)).toEqual(hand.map(({ radiant }) => radiant));
      expect(next.map(({ id }) => id).filter((_, index) => index !== slot)).toEqual(hand.map(({ id }) => id).filter((_, index) => index !== slot));
      expect(next[slot]?.id).not.toBe(hand[slot]?.id);
      expect(new Set(next.map(({ id }) => id)).size).toBe(FAN_FACES);
      expectDealable(next[slot]?.id ?? "");
      hand = next;
    }
  });
});
