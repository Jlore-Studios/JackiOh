// The emote pool and the dealt hand on the client (R1340–R1343) agree with the Rust ones, and the WASM
// deal is the server's.

import { describe, expect, it } from "vitest";

import type { EmoteId } from "@jackioh/shared";
import { COLLECTED_EMOTE_IDS, DEALT_EMOJI_EMOTE_IDS, EMOJI_EMOTE_IDS, EMOTE_HAND_SIZE, EMOTE_HAND_VOICE, EMOTE_IDS, VOICE_EMOTE_IDS, isVoiceEmote } from "@jackioh/shared";
import { dealEmoteHand } from "@jackioh/engine";

import type { EmoteId as GeneratedEmoteId } from "../wire/generated/EmoteId.ts";
import { dealEmoteHands } from "./deal.ts";
import { DEFAULT_EMOTE_HAND, handFor, isEmoteHand, pickedHand } from "./hand.ts";

// R1340: the hand-kept union and the one ts-rs writes from Rust's `EmoteId` are the same set of
// strings, or this file does not typecheck.
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const POOL_TYPES_AGREE: Same<EmoteId, GeneratedEmoteId> = true;

const SEEDS = Array.from({ length: 300 }, (_, i) => `seed-${i.toString(16)}`);

describe("R1340 the pool the client spells", () => {
  it("R1340 R10041002 the five voice lines, the nineteen emoji a deal draws from, then the collected, the same as the engine's", () => {
    expect(POOL_TYPES_AGREE).toBe(true);
    expect(EMOTE_IDS).toHaveLength(48);
    expect(VOICE_EMOTE_IDS).toHaveLength(5);
    expect(DEALT_EMOJI_EMOTE_IDS).toHaveLength(19);
    expect(COLLECTED_EMOTE_IDS).toHaveLength(24);
    expect(EMOJI_EMOTE_IDS).toEqual([...DEALT_EMOJI_EMOTE_IDS, ...COLLECTED_EMOTE_IDS]);
    expect(EMOTE_IDS).toEqual([...VOICE_EMOTE_IDS, ...EMOJI_EMOTE_IDS]);
    // Over a sweep of seeds the engine deals every free emote and no collected one.
    const dealt = new Set<string>();
    for (const seed of SEEDS) {
      for (const id of [...dealEmoteHand(seed, "p1"), ...dealEmoteHand(seed, "p2")]) dealt.add(id);
    }
    expect([...dealt].sort()).toEqual([...VOICE_EMOTE_IDS, ...DEALT_EMOJI_EMOTE_IDS].sort());
  });
});

describe("R1341 the hand the engine deals, over WASM", () => {
  it("R1341 is the server's: the same eight the Rust deal pins for seed-actor's p1", () => {
    expect(dealEmoteHand("seed-actor", "p1")).toEqual(["greetings", "thanks", "threaten", "laugh", "wahWah", "wave", "thumbsUp", "party"]);
  });

  it("R1341 holds EMOTE_HAND_VOICE voice lines and the rest emoji, EMOTE_HAND_SIZE distinct, in the pool's order", () => {
    for (const seed of SEEDS) {
      for (const seat of ["p1", "p2"] as const) {
        const hand = dealEmoteHand(seed, seat);
        expect(hand, `${seed} ${seat}`).toHaveLength(EMOTE_HAND_SIZE);
        expect(new Set(hand).size).toBe(EMOTE_HAND_SIZE);
        expect(hand.filter((id) => isVoiceEmote(id))).toHaveLength(EMOTE_HAND_VOICE);
        const positions = hand.map((id) => EMOTE_IDS.indexOf(id));
        expect(positions).toEqual([...positions].sort((a, b) => a - b));
        expect(isEmoteHand(hand)).toBe(true);
      }
    }
  });

  it("R1341 a game on this device deals both seats from its seed, the same on every call (a reload, a resumed game)", () => {
    const hands = dealEmoteHands("practice-7f3a");
    expect(hands).toEqual({ p1: dealEmoteHand("practice-7f3a", "p1"), p2: dealEmoteHand("practice-7f3a", "p2") });
    expect(dealEmoteHands("practice-7f3a")).toEqual(hands);
    expect(hands.p1).not.toEqual(hands.p2);
  });

  it("R1341 an unknown seat is the engine's refusal, not a hand", () => {
    expect(() => dealEmoteHand("seed", "p3" as "p1")).toThrow();
  });
});

describe("R1342 R1343 reading a hand off the wire, and the default before one arrives", () => {
  it("R1342 a hand is exactly EMOTE_HAND_SIZE distinct pool ids", () => {
    const hand = dealEmoteHand("seed-wire", "p2");
    expect(isEmoteHand(hand)).toBe(true);
    expect(isEmoteHand(hand.slice(1))).toBe(false);
    expect(isEmoteHand([...hand, "sob"])).toBe(false);
    expect(isEmoteHand([...hand.slice(1), hand[1]])).toBe(false);
    expect(isEmoteHand([...hand.slice(1), "poke"])).toBe(false);
    expect(isEmoteHand(null)).toBe(false);
    expect(isEmoteHand("greetings")).toBe(false);
  });

  it("R1343 the default hand has a dealt hand's shape and only R643's ten ids", () => {
    expect(isEmoteHand([...DEFAULT_EMOTE_HAND])).toBe(true);
    expect(DEFAULT_EMOTE_HAND.filter((id) => isVoiceEmote(id))).toHaveLength(EMOTE_HAND_VOICE);
    expect(DEFAULT_EMOTE_HAND.every((id) => EMOTE_IDS.indexOf(id) < 10)).toBe(true);
    expect(handFor(null, "p1")).toEqual(DEFAULT_EMOTE_HAND);
    expect(handFor({ p2: dealEmoteHand("s", "p2") }, "p1")).toEqual(DEFAULT_EMOTE_HAND);
    expect(handFor({ p2: dealEmoteHand("s", "p2") }, "p2")).toEqual(dealEmoteHand("s", "p2"));
  });
});

describe("R10041000 a hand a player may pick", () => {
  it("R10041000 is three voice lines and five emoji, listed in the pool's order whatever order it was picked in", () => {
    const picked: EmoteId[] = ["void-stare", "threaten", "sob", "greetings", "popcorn", "oops", "fire", "crown"];
    expect(pickedHand(picked)).toEqual(["greetings", "oops", "threaten", "sob", "fire", "popcorn", "crown", "void-stare"]);
    expect(pickedHand(["wellPlayed", ...picked.filter((id) => id !== "sob")]), "four lines").toBeNull();
    expect(pickedHand(["party", ...picked.filter((id) => id !== "oops")]), "two lines").toBeNull();
    expect(pickedHand(picked.slice(1))).toBeNull();
    expect(pickedHand([...picked.slice(1), "sob"])).toBeNull();
    expect(pickedHand([...picked.slice(1), "an-emote-from-a-newer-client"])).toBeNull();
    expect(pickedHand(null)).toBeNull();
  });
});
