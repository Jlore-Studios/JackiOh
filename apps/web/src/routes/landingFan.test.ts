// The landing fan's deal (landingFan.ts, R374): each case deals from a seeded source of randomness,
// so it gets the same hand every run.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { DEALT_PORTRAIT_IDS, PORTRAITS, type CardDef } from "@jackioh/shared";
import { describe, expect, it, vi } from "vitest";

import { resetCosmeticsForTests, writeCardPick } from "../cards/cosmetics.ts";
import { nameTier, textTier } from "../cards/fit.ts";
import { FULL_ART_CARDS, isFullArtCard } from "../cards/fullArt.ts";
import { faceModel } from "../cards/model.ts";
import { faceLines, overLimit } from "../cards/fit.ts";
import { FEATURE_WEIGHT_DENSE, FEATURE_WEIGHT_PLAIN, FULL_ART_WEIGHT_FACTOR } from "../stats/config.ts";
import { seeded } from "../test/random.ts";
import type { FaceCall } from "../wire/generated/FaceCall.ts";
import {
  EVEN,
  FAN_CARD_MAX_PX,
  FAN_FACES,
  FAN_RADIANT_AT,
  FAN_TEXT_LIMIT,
  LANDING_DEAL_FACE_BUDGET,
  corePool,
  dealLandingFan,
  fanPool,
  favoringFullArt,
  featureWeight,
  fitsTheFan,
  pickWeighted,
  resetLandingFanCachesForTests,
  rotateFan,
  rotationPool,
  sampleFittingCard,
  shippedPool,
} from "./landingFan.ts";
import { fanPrintsWords } from "./landingFanCopy.tsx";

/** Every `face` call the fan's deals made since the calls were last cleared, in order. */
const faceCalls = vi.hoisted(() => [] as FaceCall[]);

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...real,
    face: (request: FaceCall) => {
      faceCalls.push(request);
      return real.face(request);
    },
  };
});

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "../../../..");
const CATALOG = JSON.parse(readFileSync(resolve(REPO, "crates/cards/catalog.json"), "utf8")) as Record<string, CardDef>;

const SEEDS = Array.from({ length: 200 }, (_, i) => i + 1);

describe("R374 the landing fan is dealt at random", () => {
  it("R374 the pool is every non-token Core card, exactly as the catalog holds it", () => {
    // R374 deals from Core; Classic and Classic+ (R380) share the catalog but not the landing hand.
    const expected = Object.values(CATALOG).filter((def) => !def.token && def.set === "Core");
    expect(corePool()).toEqual(expected);
  });

  it("R374 every deal is four real cards of four rarities, the middle one Radiant", () => {
    for (const seed of SEEDS) {
      const hand = dealLandingFan(seeded(seed));
      expect(hand, `seed ${String(seed)}`).toHaveLength(FAN_FACES);
      expect(new Set(hand.map(({ def }) => def.rarity)).size, `seed ${String(seed)}`).toBe(FAN_FACES);
      expect(hand.map(({ radiant }) => radiant)).toEqual([0, 1, 2, 3].map((at) => at === FAN_RADIANT_AT));
      for (const { def } of hand) {
        expect(def.token).toBe(false);
        expect(def).toEqual(CATALOG[def.id]);
      }
    }
  });

  it("R374 the same source deals the same hand, and different visits deal different hands", () => {
    const ids = (seed: number): string[] => dealLandingFan(seeded(seed)).map(({ def }) => def.id);
    expect(ids(7)).toEqual(ids(7));
    const hands = new Set(SEEDS.map((seed) => ids(seed).join(",")));
    expect(hands.size).toBeGreaterThan(SEEDS.length / 2);
    const seen = new Set(SEEDS.flatMap(ids));
    expect(seen.size).toBeGreaterThan(corePool().length / 2);
  });

  it("R374 a source at its edges (0, and just under 1) still deals a legal hand", () => {
    for (const value of [0, 0.999999999]) {
      const hand = dealLandingFan(() => value);
      expect(hand).toHaveLength(FAN_FACES);
      expect(new Set(hand.map(({ def }) => def.rarity)).size).toBe(FAN_FACES);
    }
  });

  it("R374 a pool with fewer rarities deals fewer cards and repeats none; an empty one deals none", () => {
    const twoRarities = corePool().filter((def) => def.rarity === "Common" || def.rarity === "Rare");
    const hand = dealLandingFan(seeded(3), twoRarities);
    expect(hand).toHaveLength(2);
    expect(new Set(hand.map(({ def }) => def.rarity))).toEqual(new Set(["Common", "Rare"]));
    expect(dealLandingFan(seeded(3), [])).toEqual([]);
  });
});

describe("R639 the rotation's pool", () => {
  it("R639 is every non-token card of the shipped sets, Meditative included since v0.3.0, Meditative+ since v0.4.0, Stinkyscape, Training Grounds, Stinkyscape+, Felinors vs Humans, Stinkyscape++, Vainglorious and Vainglorious+ since their releases, as the catalog holds it", () => {
    // #2204: Training Grounds ships, so its 60 cards join the pool; #3573: so do Stinkyscape+'s 166; #5222:
    // Felinors vs Humans' 197; #5677: Stinkyscape++'s 43; #8144: Vainglorious' 219; #9663: and Vainglorious+'s 22.
    const SETS: readonly string[] = ["Core", "Classic", "Classic+", "Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++", "Vainglorious", "Vainglorious+"];
    const expected = Object.values(CATALOG).filter((def) => !def.token && SETS.includes(def.set));
    expect(shippedPool()).toEqual(expected);
    expect(shippedPool().length).toBeGreaterThan(corePool().length);
    expect(new Set(shippedPool().map((def) => def.set))).toEqual(new Set(SETS));
  });
});

describe("R639 favoring the cards that print at full size", () => {
  it("R639 a card whose name and text fit the two shortest tiers weighs more than one that needs shrinking, and none weighs 0", () => {
    expect(FEATURE_WEIGHT_PLAIN).toBeGreaterThan(FEATURE_WEIGHT_DENSE);
    expect(FEATURE_WEIGHT_DENSE).toBeGreaterThan(0);
    const weights = shippedPool().map((def) => featureWeight(def));
    expect(new Set(weights)).toEqual(new Set([FEATURE_WEIGHT_PLAIN, FEATURE_WEIGHT_DENSE]));
    for (const def of shippedPool()) {
      const face = faceModel({ defId: def.id, def, radiant: false });
      const fits = ["s", "m"].includes(nameTier(face.name)) && ["s", "m"].includes(textTier(face.text.full));
      // R1017002: a full-art card prints its art and no words in the fan, so it counts as plain; a
      // Training Grounds Legacy card of one prints its words (R2511000), so it is held to them.
      const plain = fits || isFullArtCard(def.id);
      expect(featureWeight(def), def.id).toBe(plain ? FEATURE_WEIGHT_PLAIN : FEATURE_WEIGHT_DENSE);
    }
  });

  it("R639 a weighted draw picks plain cards more often, and still reaches every card", () => {
    const plain = shippedPool().filter((def) => featureWeight(def) === FEATURE_WEIGHT_PLAIN);
    const dense = shippedPool().filter((def) => featureWeight(def) === FEATURE_WEIGHT_DENSE);
    expect(plain.length).toBeGreaterThan(0);
    expect(dense.length).toBeGreaterThan(0);

    const random = seeded(99);
    const drawn = new Map<string, number>();
    const draws = 40_000;
    for (let i = 0; i < draws; i += 1) {
      const def = pickWeighted(shippedPool(), random, featureWeight);
      if (def !== undefined) drawn.set(def.id, (drawn.get(def.id) ?? 0) + 1);
    }
    const average = (cards: readonly CardDef[]): number =>
      cards.reduce((sum, def) => sum + (drawn.get(def.id) ?? 0), 0) / cards.length;
    // Per card, a plain one comes up about FEATURE_WEIGHT_PLAIN / FEATURE_WEIGHT_DENSE times as often.
    const ratio = average(plain) / average(dense);
    expect(ratio).toBeGreaterThan((FEATURE_WEIGHT_PLAIN / FEATURE_WEIGHT_DENSE) * 0.8);
    expect(ratio).toBeLessThan((FEATURE_WEIGHT_PLAIN / FEATURE_WEIGHT_DENSE) * 1.25);
    expect(dense.every((def) => (drawn.get(def.id) ?? 0) > 0)).toBe(true);
  });

  it("R639 a weight that is not above 0, or not a number, counts as 1, so no card is out of reach", () => {
    const [a, b] = shippedPool();
    if (a === undefined || b === undefined) throw new Error("pool too small");
    const weigh = (def: CardDef): number => (def.id === a.id ? 0 : Number.NaN);
    const seen = new Set<string>();
    const random = seeded(4);
    for (let i = 0; i < 200; i += 1) seen.add(pickWeighted([a, b], random, weigh)?.id ?? "");
    expect(seen).toEqual(new Set([a.id, b.id]));
    expect(pickWeighted([], random)).toBeUndefined();
  });

  it("R639 the draw is the seed's: the same source picks the same card, and the edges of the source stay in range", () => {
    expect(pickWeighted(shippedPool(), seeded(8), featureWeight)?.id).toBe(pickWeighted(shippedPool(), seeded(8), featureWeight)?.id);
    for (const value of [0, 0.999999999, 1]) {
      expect(pickWeighted(shippedPool(), () => value, featureWeight)).toBeDefined();
    }
  });

  it("R639 a deal from the whole pool is still four cards of four rarities with the middle one Radiant", () => {
    for (const seed of SEEDS) {
      const hand = dealLandingFan(seeded(seed), shippedPool(), featureWeight);
      expect(hand, `seed ${String(seed)}`).toHaveLength(FAN_FACES);
      expect(new Set(hand.map(({ def }) => def.rarity)).size).toBe(FAN_FACES);
      expect(hand.map(({ radiant }) => radiant)).toEqual([0, 1, 2, 3].map((at) => at === FAN_RADIANT_AT));
    }
  });
});

describe("R639 one rotation step", () => {
  it("R639 swaps the slot for a card of the same rarity the fan is not showing, keeps the others and the Radiant slot", () => {
    for (const seed of SEEDS) {
      const hand = dealLandingFan(seeded(seed), shippedPool(), featureWeight);
      for (const slot of [0, 1, 2, 3]) {
        const next = rotateFan(hand, slot, seeded(seed + 1000));
        expect(next).toHaveLength(hand.length);
        expect(next[slot]?.def.id).not.toBe(hand[slot]?.def.id);
        expect(next[slot]?.def.rarity).toBe(hand[slot]?.def.rarity);
        expect(next[slot]?.radiant).toBe(hand[slot]?.radiant);
        expect(next.filter((_, at) => at !== slot)).toEqual(hand.filter((_, at) => at !== slot));
        expect(new Set(next.map(({ def }) => def.id)).size).toBe(next.length);
      }
    }
  });

  it("R639 takes the slot modulo the hand, so a counter that keeps rising keeps rotating", () => {
    const hand = dealLandingFan(seeded(5), shippedPool(), featureWeight);
    expect(rotateFan(hand, 5, seeded(6))).toEqual(rotateFan(hand, 1, seeded(6)));
    expect(rotateFan(hand, -1, seeded(6))).toEqual(rotateFan(hand, 3, seeded(6)));
  });

  it("R639 keeps a slot that has nothing to swap in, and an empty hand stays empty", () => {
    const hand = dealLandingFan(seeded(5), shippedPool(), featureWeight);
    // A pool of only the cards on show leaves nothing of any rarity to bring in.
    expect(rotateFan(hand, 0, seeded(1), hand.map(({ def }) => def))).toEqual(hand);
    expect(rotateFan([], 0, seeded(1))).toEqual([]);
  });

  it("R639 over many steps it brings in cards of every set", () => {
    let hand = dealLandingFan(seeded(21), shippedPool(), featureWeight);
    const random = seeded(22);
    const sets = new Set<string>();
    for (let step = 0; step < 200; step += 1) {
      hand = rotateFan(hand, step, random);
      for (const { def } of hand) sets.add(def.set);
    }
    expect(sets).toEqual(new Set(["Core", "Classic", "Classic+", "Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++", "Vainglorious", "Vainglorious+"]));
  });
});

describe("R704 swaps below the threshold", () => {
  it("R704 a step among Core's cards keeps the rarities, repeats none, and reaches every card evenly", () => {
    for (const seed of SEEDS) {
      const hand = dealLandingFan(seeded(seed));
      for (const slot of [0, 1, 2, 3]) {
        const next = rotateFan(hand, slot, seeded(seed + 1000), corePool(), EVEN);
        expect(next, `seed ${String(seed)} slot ${String(slot)}`).toHaveLength(hand.length);
        expect(next[slot]?.def.id).not.toBe(hand[slot]?.def.id);
        expect(next[slot]?.def.rarity).toBe(hand[slot]?.def.rarity);
        expect(next[slot]?.def.set).toBe("Core");
        expect(next[slot]?.radiant).toBe(hand[slot]?.radiant);
        expect(next.filter((_, at) => at !== slot)).toEqual(hand.filter((_, at) => at !== slot));
        expect(new Set(next.map(({ def }) => def.id)).size).toBe(next.length);
      }
    }
    // Evenly: every Core card of the slot's rarity that fits the fan arrives, about as often
    // as every other (#4511: the sampler never deals a card that does not fit).
    const hand = dealLandingFan(seeded(5));
    const rarity = hand[0]?.def.rarity;
    const pool = corePool().filter((def) => def.rarity === rarity && fitsTheFan(def, false));
    expect(pool.length).toBeGreaterThan(1);
    const arrivals = new Map<string, number>();
    const random = seeded(6);
    let current = hand;
    for (let step = 0; step < 20_000; step += 1) {
      current = rotateFan(current, 0, random, corePool(), EVEN);
      const id = current[0]?.def.id;
      if (id !== undefined) arrivals.set(id, (arrivals.get(id) ?? 0) + 1);
    }
    expect([...arrivals.keys()].sort()).toEqual(pool.map((def) => def.id).sort());
    const counts = [...arrivals.values()];
    expect(Math.max(...counts) / Math.min(...counts)).toBeLessThan(1.5);
  });
});

/**
 * The full-art cards the fan may deal (R2655001: the registry's, the heroes' among them). The Training
 * Grounds Legacy cards of Mr. Vanilla (#43), Duplicating Felinors (#44) and Jlockeed Shredder-10 (#48)
 * have ids of their own (R2511000) and print no full art.
 */
const HEROES = shippedPool().filter((def) => isFullArtCard(def.id));
/** The names of the registry's full-art cards. */
const FULL_ART_CARD_NAMES: ReadonlySet<string> = new Set([...FULL_ART_CARDS].map((id) => CATALOG[id]?.name ?? id));
/** The shipped Legacy cards of a full-art card, which print no full art. */
const HERO_LEGACY = shippedPool().filter(
  (def) => def.tags.includes("Legacy") && FULL_ART_CARD_NAMES.has(def.name.replace(/^Legacy: /, "")) && !isFullArtCard(def.id),
);
const RARITIES = ["Common", "Rare", "Epic", "Legendary", "Mythic"] as const;

describe("R1017002 the fan deals only cards that print whole on it", () => {
  it("R1017002 a card fits when both its faces print full art, or their whole text with no short form within FAN_TEXT_LIMIT", () => {
    expect(FAN_TEXT_LIMIT).toEqual({ charsPerLine: 25, lines: 5 });
    for (const fullArt of [true, false]) {
      for (const def of shippedPool()) {
        const expected = [false, true].every((radiant) => {
          if (fullArt && isFullArtCard(def.id)) return true;
          const text = faceModel({ defId: def.id, def, radiant }).text.full;
          return !faceModel({ defId: def.id, def, radiant }).hasShortForm && faceLines(text, FAN_TEXT_LIMIT.charsPerLine) <= FAN_TEXT_LIMIT.lines;
        });
        expect(fitsTheFan(def, fullArt), `${def.id} with full art ${fullArt ? "on" : "off"}`).toBe(expected);
      }
      expect(fanPool(fullArt)).toEqual(corePool().filter((def) => fitsTheFan(def, fullArt)));
      expect(rotationPool(fullArt)).toEqual(shippedPool().filter((def) => fitsTheFan(def, fullArt)));
    }
  });

  it("R1017002 R2655001 a short form, a text over the limit and a Radiant face over it each keep a card out; a full-art card is in", () => {
    const byId = new Map(shippedPool().map((def) => [def.id, def]));
    const card = (id: string): CardDef => {
      const def = byId.get(id);
      if (def === undefined) throw new Error(`no ${id}`);
      return def;
    };
    const text = (id: string, radiant: boolean): string => faceModel({ defId: id, def: card(id), radiant }).text.full;
    // Reach the Summit and Combo-Index print short forms; Recycling Initiative's base face fits and its
    // Radiant face does not.
    for (const id of ["meditative-008", "core-093", "core-039"]) expect(fitsTheFan(card(id), true), id).toBe(false);
    // KY's Papaya's text runs past 5 lines of 25, so it fits only as a full-art card (R2655001, #2655).
    expect(overLimit(text("classicplus-062", false), FAN_TEXT_LIMIT)).toBe(true);
    expect(fitsTheFan(card("classicplus-062"), true)).toBe(true);
    expect(fitsTheFan(card("classicplus-062"), false)).toBe(false);
    expect(overLimit(text("core-039", false), FAN_TEXT_LIMIT)).toBe(false);
    expect(overLimit(text("core-039", true), FAN_TEXT_LIMIT)).toBe(true);
    // Every full-art card is in while full art is on; off, each is held to its text. A card is one
    // exactly when the registry has its full art, the first six heroes' cards among them.
    for (const def of shippedPool()) expect(HEROES.includes(def), def.id).toBe(FULL_ART_CARDS.has(def.id));
    for (const portrait of DEALT_PORTRAIT_IDS.map((id) => PORTRAITS[id])) expect(HEROES.some((def) => def.name === portrait.cardName), portrait.cardName).toBe(true);
    for (const def of HEROES) {
      expect(fitsTheFan(def, true), def.name).toBe(true);
      expect(rotationPool(true), def.name).toContain(def);
      if (def.set === "Core") expect(fanPool(true), def.name).toContain(def);
      const words = [false, true].every((radiant) => !overLimit(text(def.id, radiant), FAN_TEXT_LIMIT));
      expect(fitsTheFan(def, false), def.name).toBe(words);
    }
    // Gary the Gambler fits by its text too since #4783 took its keyword coin off.
    expect(fitsTheFan(card("core-004"), false)).toBe(true);
    // R2511000: a Legacy card of a hero's card is held to its text, full art on or off.
    expect(HERO_LEGACY.map((def) => def.id).sort()).toEqual(["traininggrounds-043", "traininggrounds-044", "traininggrounds-048"]);
    for (const def of HERO_LEGACY) {
      const words = [false, true].every((radiant) => !faceModel({ defId: def.id, def, radiant }).hasShortForm && !overLimit(text(def.id, radiant), FAN_TEXT_LIMIT));
      for (const fullArt of [true, false]) expect(fitsTheFan(def, fullArt), `${def.id}, full art ${fullArt ? "on" : "off"}`).toBe(words);
    }
  });

  it("R1017002 the limit is measured at landing.css's widest fan card", () => {
    const sheet = readFileSync(resolve(REPO, "apps/web/src/routes/landing.css"), "utf8");
    const widths = [...sheet.matchAll(/--fan-card-w: clamp\(\d+px, [\d.]+v[wh], (\d+)px\)/g)].map((match) => Number(match[1]));
    expect(widths.length).toBeGreaterThan(0);
    expect(Math.max(...widths)).toBe(FAN_CARD_MAX_PX);
  });

  it("R1017002 every rarity keeps at least two cards in both pools, so the fan deals four rarities and every slot can swap", () => {
    for (const fullArt of [true, false]) {
      for (const pool of [fanPool(fullArt), rotationPool(fullArt)]) {
        for (const rarity of RARITIES) {
          expect(pool.filter((def) => def.rarity === rarity).length, `${rarity}, full art ${fullArt ? "on" : "off"}`).toBeGreaterThanOrEqual(2);
        }
      }
      for (const seed of SEEDS) {
        const hand = dealLandingFan(seeded(seed), fanPool(fullArt), favoringFullArt(EVEN, fullArt), fullArt);
        expect(hand).toHaveLength(FAN_FACES);
        for (const { def } of hand) expect(fitsTheFan(def, fullArt), def.id).toBe(true);
      }
    }
  });

describe("#4511 the sampler deals from a few draws, not every card's faces", () => {
  it("#4511 the sampler deals each fitting card with its weighted share and never deals an unfitting one", () => {
    const fitting = shippedPool()
      .filter((def) => fitsTheFan(def, false))
      .slice(0, 5);
    expect(fitting).toHaveLength(5);
    const unfitting = shippedPool().find((def) => !fitsTheFan(def, false));
    if (unfitting === undefined) throw new Error("the pool holds a card that does not fit");
    const pool = [...fitting, unfitting];
    // Alternating weights 1 and 3 over maxWeight 4; the unfitting card would weigh 1, like today's draws.
    const weighs = [1, 3, 1, 3, 1];
    const weigh = (def: CardDef): number => weighs[fitting.indexOf(def)] ?? 1;
    const random = seeded(77);
    const seen = new Map<string, number>();
    const DRAWS = 20_000;
    for (let i = 0; i < DRAWS; i += 1) {
      const def = sampleFittingCard(pool, random, weigh, false, 4);
      if (def === undefined) throw new Error("a pool with fitting cards always deals one");
      seen.set(def.id, (seen.get(def.id) ?? 0) + 1);
    }
    expect(seen.has(unfitting.id)).toBe(false);
    // A uniform proposal with weight/maxWeight acceptance deals each fitting card its weight over
    // the fitting cards' summed weights (R374, R639, R704, R1017002, as `pickWeighted` has it).
    const total = weighs.reduce((sum, weight) => sum + weight, 0);
    for (const [at, def] of fitting.entries()) {
      const share = (weighs[at] ?? 1) / total;
      const frequency = (seen.get(def.id) ?? 0) / DRAWS;
      expect(Math.abs(frequency - share), def.id).toBeLessThan(share * 0.15);
    }
  });

  it("#4511 without an acceptance the sampler falls back to today's full filter", () => {
    const commons = shippedPool().filter((def) => def.rarity === "Common");
    const fitting = commons.filter((def) => fitsTheFan(def, false));
    expect(fitting.length).toBeGreaterThan(1);
    // A source at its edge accepts nothing, so every draw misses and the fallback deals.
    const stuck = (): number => 0.999999999;
    expect(sampleFittingCard(commons, stuck, featureWeight, false)).toEqual(pickWeighted(fitting, stuck, featureWeight));
    // A rarity with no fitting card deals nothing, as today's filter does.
    const bare = commons.filter((def) => !fitsTheFan(def, false));
    expect(bare.length).toBeGreaterThan(0);
    expect(sampleFittingCard(bare, seeded(3), featureWeight, false)).toBeUndefined();
  });

  it("#4511 dealing a returning player's fan costs at most LANDING_DEAL_FACE_BUDGET face calls", () => {
    for (const seed of SEEDS.slice(0, 40)) {
      // From cold caches, as a fresh page load deals: today's full filter would cross for every
      // shipped card's two faces, the sampler only for the cards it draws.
      resetLandingFanCachesForTests();
      faceCalls.length = 0;
      const hand = dealLandingFan(seeded(seed), shippedPool(), favoringFullArt(featureWeight, true), true);
      expect(hand, `seed ${String(seed)}`).toHaveLength(FAN_FACES);
      for (const { def } of hand) expect(fitsTheFan(def, true), def.id).toBe(true);
      expect(faceCalls.length, `seed ${String(seed)}`).toBeLessThanOrEqual(LANDING_DEAL_FACE_BUDGET);
    }
  });
});

  it("R1017002 a full-art card weighs FULL_ART_WEIGHT_FACTOR times as much while full art is on, and as any card while it is off", () => {
    expect(FULL_ART_WEIGHT_FACTOR).toBeGreaterThan(1);
    const other = corePool().find((def) => !isFullArtCard(def.id));
    if (other === undefined) throw new Error("no other card");
    for (const def of HEROES) {
      expect(favoringFullArt(EVEN, true)(def), def.name).toBe(FULL_ART_WEIGHT_FACTOR);
      expect(favoringFullArt(EVEN, false)(def), def.name).toBe(1);
      expect(favoringFullArt(featureWeight, true)(def), def.name).toBe(FEATURE_WEIGHT_PLAIN * FULL_ART_WEIGHT_FACTOR);
    }
    expect(favoringFullArt(EVEN, true)(other)).toBe(1);
    // R2511000: a Legacy card of a hero's card prints no full art, so it weighs as any card.
    for (const def of HERO_LEGACY) expect(favoringFullArt(EVEN, true)(def), def.id).toBe(1);
    expect(favoringFullArt(featureWeight, true)(other)).toBe(featureWeight(other));
    // Drawn among the Core Commons that fit, the heroes' share grows by about the factor.
    const commons = fanPool(true).filter((def) => def.rarity === "Common");
    const heroes = commons.filter((def) => isFullArtCard(def.id)).length;
    const random = seeded(9);
    let drawn = 0;
    const DRAWS = 20_000;
    for (let i = 0; i < DRAWS; i += 1) {
      const def = pickWeighted(commons, random, favoringFullArt(EVEN, true));
      if (def !== undefined && isFullArtCard(def.id)) drawn += 1;
    }
    const share = (heroes * FULL_ART_WEIGHT_FACTOR) / (commons.length - heroes + heroes * FULL_ART_WEIGHT_FACTOR);
    expect(drawn / DRAWS).toBeCloseTo(share, 1);
  });
});

describe("R9366000 a full-art card whose equipped look prints its words is held to its text", () => {
  const PAPAYA = "classicplus-062";
  const card = (id: string): CardDef => {
    const def = shippedPool().find((each) => each.id === id);
    if (def === undefined) throw new Error(`no card ${id}`);
    return def;
  };
  /** Two cards of one rarity: one that fits only as full art, one that fits by its words. */
  const pool = (): CardDef[] => {
    const papaya = card(PAPAYA);
    const other = shippedPool().find((def) => def.rarity === papaya.rarity && !isFullArtCard(def.id) && fitsTheFan(def, false));
    if (other === undefined) throw new Error("no card of the Papaya's rarity fits by its words");
    return [papaya, other];
  };

  it("R9366000 a full-art card whose equipped look prints its words is dealt and swapped in only when they fit", () => {
    resetCosmeticsForTests();
    const [papaya, other] = pool() as [CardDef, CardDef];
    // A foil on a Papaya whose full art the viewer does not own: the look prints its words.
    writeCardPick(PAPAYA, "foil", "foil-glitter");
    const unowned = fanPrintsWords(new Map(), true, true);
    const owned = fanPrintsWords(new Map([[PAPAYA, new Set(["version-full-art"])]]), true, true);
    const unread = fanPrintsWords(null, true, true);
    const visitor = fanPrintsWords(null, false, true);
    expect([unowned(papaya), unread(papaya), owned(papaya), visitor(papaya)]).toEqual([true, true, false, false]);
    expect(unowned(other)).toBe(false);

    for (const seed of SEEDS.slice(0, 40)) {
      const deal = (printsWords: (def: CardDef) => boolean): string[] =>
        dealLandingFan(seeded(seed), [papaya, other], EVEN, true, printsWords).map(({ def }) => def.id);
      expect(deal(unowned)).toEqual([other.id]);
      expect(deal(unread)).toEqual([other.id]);
    }
    const hand = [{ def: other, radiant: false }];
    const swap = (printsWords: (def: CardDef) => boolean): string[] =>
      rotateFan(hand, 0, seeded(3), [papaya, other], EVEN, true, printsWords).map(({ def }) => def.id);
    expect(swap(unowned)).toEqual([other.id]);
    expect(swap(owned)).toEqual([PAPAYA]);
    expect(swap(visitor)).toEqual([PAPAYA]);
    resetCosmeticsForTests();
  });

  it("R9366000 equipped cosmetics do not change a card's weight", () => {
    resetCosmeticsForTests();
    // Every Core full-art card fits by its words, so held to them it deals exactly as before.
    for (const def of corePool()) if (isFullArtCard(def.id)) writeCardPick(def.id, "foil", "foil-glitter");
    const printsWords = fanPrintsWords(new Map(), true, true);
    for (const seed of SEEDS) {
      const weigh = favoringFullArt(EVEN, true);
      expect(dealLandingFan(seeded(seed), corePool(), weigh, true, printsWords)).toEqual(
        dealLandingFan(seeded(seed), corePool(), weigh, true),
      );
    }
    resetCosmeticsForTests();
  });

  it("R9366000 the deal keeps LANDING_DEAL_FACE_BUDGET with every full-art card printing its words", () => {
    for (const seed of SEEDS.slice(0, 40)) {
      resetLandingFanCachesForTests();
      faceCalls.length = 0;
      const hand = dealLandingFan(seeded(seed), shippedPool(), favoringFullArt(featureWeight, true), true, (def) =>
        isFullArtCard(def.id),
      );
      expect(hand, `seed ${String(seed)}`).toHaveLength(FAN_FACES);
      for (const { def } of hand) expect(fitsTheFan(def, false), def.id).toBe(true);
      expect(faceCalls.length, `seed ${String(seed)}`).toBeLessThanOrEqual(LANDING_DEAL_FACE_BUDGET);
    }
  });
});
