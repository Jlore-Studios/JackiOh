import { describe, expect, it } from "vitest";

import type { BgResult } from "@jackioh/run";

import { armorWords, seatState, vitalsWords } from "./heroState.ts";

const fight = (outcome: BgResult["outcome"], damage: number): BgResult => ({ round: 3, foe: { seat: 1, ghost: false }, outcome, damage });

describe("R9951000 a seat's state", () => {
  it("R9951000 a place taken says who won and who is out, a player who conceded with Health left included", () => {
    expect(seatState({ place: 1 })).toBe("won");
    expect(seatState({ place: 1 }, fight("lost", 4))).toBe("won");
    // Only the place is asked: a player who conceded keeps their Health.
    for (const place of [2, 8]) expect(seatState({ place }, fight("won", 0))).toBe("out");
  });

  it("R9951000 one still in is hurt by the last fight's damage alone, and by nothing while its result is held back", () => {
    expect(seatState({ place: null }, fight("lost", 4))).toBe("hurt");
    expect(seatState({ place: null }, fight("lost", 0))).toBe("idle");
    expect(seatState({ place: null }, fight("won", 4))).toBe("idle");
    expect(seatState({ place: null }, fight("tied", 0))).toBe("idle");
    expect(seatState({ place: null })).toBe("idle");
  });
});

describe("R10354005 a hero's vitals", () => {
  it("R10354005 a hero's Health and Armor in words, Health below 0 read as 0", () => {
    expect(vitalsWords(21, 4)).toBe("21 Health, 4 Armor");
    expect(vitalsWords(-14, 0)).toBe("0 Health, 0 Armor");
  });
});

describe("a hero's Armor", () => {
  it("a hero's Armor in words, 0 included", () => {
    expect(armorWords(4)).toBe("4 Armor");
    expect(armorWords(0)).toBe("0 Armor");
  });
});
