// #6063: the held Vainglorious Sovereigns set's placeholder art, one scene recipe per entry (its 15 cards, two tokens and 22 artifacts),
// drawn through the procedural painter as the Infinite Assault's (R4577009), Felinors vs Humans' (R5264000) and
// Stinkyscape++'s are (ART.md), in the storybook look of the classic family the dungeon run's sets share. A scene is
// its template (the sewers' tunnel, a night street, the sovereign's court, the wilds below the castle, a spell's
// battlefield, a place of the run) in all seven layers, its subject the card's own part, and `hashId(id)` varies its
// offsets and flips so no two are alike. No part turns (`rotate`) and no paint is gold. Only
// `VAINGLORIOUS_SOVEREIGNS_PREFIX` ids are keys, so no shipped picture moves (R503).

import { hashId, round2, seededRandom } from "./hash.ts";
import type { PaletteName, SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";
import type { SceneryPartId } from "./sceneKit.ts";

export const VAINGLORIOUS_SOVEREIGNS_PREFIX = "vainglorioussovereigns-";

export type VsTemplate = "sewer" | "street" | "court" | "wilds" | "spell" | "field";

/** The set piece a scene draws over its template: none or a Legendary's, by the rarity the card prints. */
export type VsRank = "plain" | "legendary";

/** An entry's own subject part, its paint, count and scale against the template's. */
export type VsDetail = {
  readonly prop?: SceneryPartId;
  readonly paint?: PaletteName;
  readonly count?: number;
  readonly size?: number;
};

/** Every entry, tokens included, in catalog order. */
export const VAINGLORIOUS_SOVEREIGNS_SCENE_CARDS: readonly (readonly [string, VsTemplate, VsRank, VsDetail?])[] = [
  ["vainglorioussovereigns-001-1", "wilds", "plain", { prop: "dino", paint: "lime-400" }], // Happy Dino
  ["vainglorioussovereigns-006-1", "spell", "legendary", { prop: "well", size: 1.2 }], // The True Wish
  ["vainglorioussovereigns-008-1", "sewer", "plain", { prop: "beast", paint: "slate-400", size: 0.6 }], // Rat
  ["vainglorioussovereigns-008-2", "sewer", "plain", { prop: "beast", paint: "stone-500", size: 1.3 }], // Big Rat
  ["vainglorioussovereigns-008-3", "street", "legendary", { prop: "dog", paint: "black", size: 1.2 }], // Princess
  ["vainglorioussovereigns-008-4", "street", "legendary", { prop: "dog", paint: "wood-600", size: 1.2 }], // Cupcake
  ["vainglorioussovereigns-008-5", "sewer", "plain", { prop: "pipes", paint: "slate-700", size: 1.2 }], // The Sewers
  ["vainglorioussovereigns-008-6", "sewer", "plain", { prop: "beast", paint: "slate-400", count: 3, size: 0.5 }], // Skitter
  ["vainglorioussovereigns-013-1", "street", "plain", { prop: "ink-hearts", paint: "red-400", size: 1.4 }], // Ride-or-Die Stan
  ["vainglorioussovereigns-017-1", "field", "plain", { prop: "ghost-figure", paint: "sky-300" }], // Astral Project
  ["vainglorioussovereigns-065", "spell", "plain", { prop: "flames", paint: "violet-500", size: 1.3 }], // Shadowflame
  ["vainglorioussovereigns-066", "wilds", "plain", { prop: "rock-giant", paint: "red-600", size: 1.2 }], // Molten Giant
  ["vainglorioussovereigns-067", "court", "plain", { prop: "bread", paint: "orange-400", size: 1.4 }], // Pizza
  ["vainglorioussovereigns-068", "field", "plain", { prop: "crowd", paint: "violet-300" }], // Lightstick Ocean
  ["vainglorioussovereigns-069", "court", "plain", { prop: "star-map", paint: "sky-300", size: 1.2 }], // Star Aligner
  ["vainglorioussovereigns-070", "wilds", "plain", { prop: "goat", paint: "white" }], // Scapegoat
  ["vainglorioussovereigns-071", "field", "plain", { prop: "barn", paint: "red-600" }], // Take 'Em Upstate
  ["vainglorioussovereigns-o1", "court", "plain", { prop: "orb", paint: "sky-300", size: 0.6 }], // Weak Aura
  ["vainglorioussovereigns-o2", "court", "plain", { prop: "orb", paint: "violet-300", size: 0.8 }], // Normal Aura
  ["vainglorioussovereigns-o3", "court", "plain", { prop: "orb", paint: "violet-500", size: 1 }], // Strong Aura
  ["vainglorioussovereigns-o4", "court", "plain", { prop: "orb", paint: "violet-700", size: 1.2 }], // Oppressive Aura
  ["vainglorioussovereigns-o5", "court", "plain", { prop: "orb", paint: "red-900", size: 1.4 }], // Overpowering Aura
  ["vainglorioussovereigns-o6", "court", "plain", { prop: "eclipse", paint: "black", size: 1.4 }], // Absolute Aura
  ["vainglorioussovereigns-o7", "spell", "plain", { prop: "deck", paint: "green-900", size: 1.2 }], // Regenerating Deck
  ["vainglorioussovereigns-a1-1", "wilds", "plain", { prop: "dino", paint: "lime-400", count: 2, size: 0.8 }], // Ooo Feeding Time?
  ["vainglorioussovereigns-a1-2", "court", "plain", { prop: "fig", paint: "violet-500", size: 1.2 }], // Mana Ceiling: Fruit
  ["vainglorioussovereigns-a6-1", "wilds", "plain", { prop: "sprout", paint: "lime-400", size: 1.2 }], // Lucky Clover
  ["vainglorioussovereigns-a6-2", "field", "plain", { prop: "well", paint: "sky-300" }], // Wishful
  ["vainglorioussovereigns-a8-1", "sewer", "plain", { prop: "tombstone", paint: "stone-500" }], // Persistence
  ["vainglorioussovereigns-a11-1", "spell", "plain", { prop: "chain-length", paint: "slate-400", size: 1.2 }], // Handlock
  ["vainglorioussovereigns-a12-1", "field", "plain", { prop: "ghost-figure", paint: "violet-300", count: 3, size: 0.7 }], // Lost Ones
  ["vainglorioussovereigns-a12-2", "street", "plain", { prop: "mask", paint: "red-400", size: 1.2 }], // Masked
  ["vainglorioussovereigns-a13-1", "street", "plain", { prop: "plinth-statue", paint: "white" }], // Your Idol
  ["vainglorioussovereigns-a13-2", "street", "plain", { prop: "gate", paint: "wood-600" }], // Bias Immigration
  ["vainglorioussovereigns-a14-1", "court", "plain", { prop: "crown", paint: "orange-400", size: 1.3 }], // The Chosen Tung
  ["vainglorioussovereigns-a17-1", "field", "plain", { prop: "planet", paint: "lime-400", size: 1.2 }], // Not of this World
  ["vainglorioussovereigns-a17-2", "spell", "plain", { prop: "flame", paint: "red-600", size: 1.3 }], // Purge
  ["vainglorioussovereigns-a18-1", "field", "plain", { prop: "shovel", paint: "wood-600" }], // Honest Work
  ["vainglorioussovereigns-a18-2", "street", "plain", { prop: "ladder", paint: "wood-700" }], // Bootstraps
];

const PLACEHOLDER_SALT = 0x60630001;
const OFFSET = 6;
const EMBLEM_LEFT = 18;
const EMBLEM_RIGHT = 82;
const EMBLEM_TOP = 28;
const EMBLEM_SIZE = 5;
const PROP_SPREAD: readonly [number, number] = [12, 4];

type Vary = { move(at: number): number; flip(): 1 | -1 };

function varyFor(id: string): Vary {
  const rng = seededRandom((hashId(id) ^ PLACEHOLDER_SALT) >>> 0);
  return {
    move: (at) => round2(at + (rng() * 2 - 1) * OFFSET),
    flip: () => (rng() < 0.5 ? 1 : -1),
  };
}

function placed(v: Vary, detail: VsDetail, fallback: SceneryPartId, x: number, y: number, scale: number): ScenePlacement {
  const base: ScenePlacement = { part: detail.prop ?? fallback, x: v.move(x), y: v.move(y), scale: round2(scale * (detail.size ?? 1)), flip: v.flip() };
  const painted = detail.paint === undefined ? base : { ...base, paint: detail.paint };
  return detail.count === undefined ? painted : { ...painted, count: detail.count, spread: PROP_SPREAD };
}

// Counted parts: `stars` draws 8 to 12 shapes a copy, `motes` 3 to 6, `sparks` 3 to 5, `halo` 3.
const stars = (v: Vary): ScenePlacement => ({ part: "stars", x: v.move(50), y: v.move(20), scale: 1.6, count: 2, spread: [26, 6] });
const halo = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "halo", x: v.move(50), y: v.move(50), scale: 2, paint });
const motes = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "motes", x: v.move(50), y: v.move(42), scale: 1.2, count: 3, spread: [20, 16], paint });
const sparks = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "sparks", x: v.move(50), y: v.move(56), scale: 1.3, count: 2, spread: [16, 12], paint });

type Layers = Readonly<Record<SceneLayer, readonly ScenePlacement[]>>;

type Drawn = Pick<SceneRecipe, "sky" | "light"> & { readonly layers: Layers };

const TEMPLATES: Readonly<Record<VsTemplate, (v: Vary, detail: VsDetail) => Drawn>> = {
  // The tunnel under the city: brick walls, pipes dripping into the channel, a lantern guttering.
  sewer: (v, d) => ({
    sky: ["slate-900", "green-900"],
    light: { x: 50, y: 62, r: 34, paint: "lime-400", opacity: 0.28 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(78), y: v.move(18), scale: 0.6, fade: 0.6 }],
      far: [
        { part: "room-wall", x: 50, y: v.move(70), paint: "slate-700" },
        { part: "column", x: v.move(14), y: 76, scale: 1.5 },
        { part: "column", x: v.move(86), y: 76, scale: 1.5 },
      ],
      mid: [
        { part: "rock-floor", x: 50, y: v.move(84) },
        { part: "pipe", x: v.move(26), y: v.move(58), scale: 1.1 },
      ],
      subject: [placed(v, d, "beast", 50, 82, 1.1), { part: "slime", x: v.move(70), y: v.move(92), scale: 1, paint: "lime-400" }],
      near: [
        { part: "barrel", x: v.move(10), y: 100, scale: 1.2 },
        { part: "crate", x: v.move(90), y: 100, scale: 1.2, flip: -1 },
      ],
      light: [halo(v, "lime-400"), { part: "lantern", x: v.move(74), y: v.move(52), scale: 1 }],
      particles: [motes(v, "lime-400"), { part: "dust", x: v.move(50), y: 94, scale: 1.2 }],
    },
  }),
  // A street at night, lamps lit, the townhouses' windows glowing.
  street: (v, d) => ({
    sky: ["blue-900", "violet-700"],
    light: { x: 50, y: 52, r: 36, paint: "orange-400", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(22), y: v.move(20), scale: 0.8 }],
      far: [
        { part: "skyline", x: 50, y: v.move(62), scale: 1.1, paint: "slate-700" },
        { part: "townhouse", x: v.move(82), y: v.move(68), scale: 0.9, flip: -1 },
      ],
      mid: [
        { part: "cobbles", x: 50, y: v.move(80) },
        { part: "streetlamp", x: v.move(14), y: v.move(86), scale: 0.8 },
      ],
      subject: [placed(v, d, "dog", 50, 84, 1.2)],
      near: [
        { part: "barrel", x: v.move(88), y: 100, scale: 1.2, flip: -1 },
        { part: "crate", x: v.move(12), y: 100, scale: 1.2 },
      ],
      light: [halo(v, "orange-400"), { part: "light-shaft", x: v.move(18), y: 14, scale: 1, paint: "white" }],
      particles: [motes(v, "white"), sparks(v, "orange-400")],
    },
  }),
  // The sovereign's court: an empty throne under banners, a chandelier lit.
  court: (v, d) => ({
    sky: ["wood-900", "red-900"],
    light: { x: 50, y: 54, r: 36, paint: "orange-400", opacity: 0.32 },
    layers: {
      sky: [{ part: "chandelier", x: v.move(50), y: 10, scale: 1.2 }, stars(v)],
      far: [
        { part: "column", x: v.move(14), y: 76, scale: 1.6 },
        { part: "column", x: v.move(86), y: 76, scale: 1.6 },
        { part: "throne", x: v.move(50), y: v.move(66), scale: 1, fade: 0.85 },
      ],
      mid: [
        { part: "boards", x: 50, y: v.move(84), paint: "wood-700" },
        { part: "banner", x: v.move(24), y: v.move(80), scale: 1, paint: "red-600" },
        { part: "banner", x: v.move(76), y: v.move(80), scale: 1, flip: -1, paint: "violet-500" },
      ],
      subject: [placed(v, d, "crown", 50, 72, 1.3)],
      near: [
        { part: "candle", x: v.move(12), y: 100, scale: 1.2, count: 2, spread: [6, 2] },
        { part: "chest", x: v.move(88), y: 100, scale: 1.1, flip: -1 },
      ],
      light: [halo(v, "orange-400"), { part: "god-rays", x: v.move(50), y: 12, scale: 0.9, paint: "white" }],
      particles: [motes(v, "white"), sparks(v, "orange-400")],
    },
  }),
  // The wilds below the castle: a crag under the moon, pines and grass.
  wilds: (v, d) => ({
    sky: ["slate-900", "red-900"],
    light: { x: 50, y: 50, r: 36, paint: "red-400", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(20), y: v.move(22), scale: 0.8 }],
      far: [
        { part: "hills", x: 50, y: v.move(62), paint: "slate-800" },
        { part: "pine", x: v.move(14), y: 72, scale: 1, count: 2, spread: [6, 2], paint: "green-900" },
      ],
      mid: [
        { part: "cliff", x: v.move(80), y: v.move(70), scale: 1.2, flip: -1, paint: "slate-700" },
        { part: "rock-floor", x: 50, y: v.move(82) },
      ],
      subject: [placed(v, d, "beast", 50, 82, 1.2)],
      near: [
        { part: "pine", x: v.move(90), y: 100, scale: 1.4, paint: "green-900" },
        { part: "grass-tuft", x: v.move(18), y: 98, scale: 1.4, count: 2, spread: [8, 2] },
      ],
      light: [halo(v, "red-400"), { part: "god-rays", x: v.move(20), y: 18, scale: 0.8, paint: "orange-400" }],
      particles: [motes(v, "white"), { part: "embers", x: v.move(50), y: v.move(56), scale: 1.2 }],
    },
  }),
  // A spell over the battlefield before the castle: a rune circle, the spell's own thing over it.
  spell: (v, d) => ({
    sky: ["blue-900", "violet-700"],
    light: { x: 50, y: 56, r: 38, paint: "violet-300", opacity: 0.34 },
    layers: {
      sky: [stars(v), { part: "nebula", x: v.move(62), y: v.move(30), scale: 1.3 }],
      far: [
        { part: "hills", x: 50, y: v.move(64), paint: "slate-800" },
        { part: "tower", x: v.move(14), y: v.move(64), scale: 0.7 },
        { part: "townhouse", x: v.move(86), y: v.move(68), scale: 0.7, flip: -1, paint: "slate-700" },
      ],
      mid: [
        { part: "banner", x: v.move(22), y: v.move(84), scale: 1, paint: "red-600" },
        { part: "banner", x: v.move(80), y: v.move(84), scale: 1, flip: -1, paint: "violet-500" },
      ],
      subject: [{ part: "rune-circle", x: 50, y: v.move(88), scale: 0.8, paint: "violet-300" }, placed(v, d, "orb", 50, 60, 1.4)],
      near: [
        { part: "crate", x: v.move(12), y: 100, scale: 1.2 },
        { part: "barrel", x: v.move(88), y: 100, scale: 1.2, flip: -1 },
      ],
      light: [halo(v, "violet-300"), { part: "magic-bolt", x: v.move(50), y: v.move(40), scale: 1, paint: "sky-300" }],
      particles: [sparks(v, "white"), motes(v, "violet-300")],
    },
  }),
  // A place of the run at dusk: a square below the castle, the field's own thing set out in it.
  field: (v, d) => ({
    sky: ["blue-800", "orange-400"],
    light: { x: 50, y: 50, r: 38, paint: "orange-400", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "cloud", x: v.move(30), y: v.move(22), scale: 1.2, paint: "slate-100" }],
      far: [
        { part: "skyline", x: 50, y: v.move(62), scale: 1.1, paint: "slate-700" },
        { part: "tower", x: v.move(82), y: v.move(64), scale: 0.8, flip: -1 },
      ],
      mid: [
        { part: "cobbles", x: 50, y: v.move(78) },
        { part: "streetlamp", x: v.move(14), y: v.move(86), scale: 0.8 },
        { part: "banner", x: v.move(86), y: v.move(86), scale: 1, flip: -1, paint: "blue-700" },
      ],
      subject: [placed(v, d, "market-stall", 50, 84, 1)],
      near: [
        { part: "barrel", x: v.move(10), y: 100, scale: 1.2 },
        { part: "crate", x: v.move(90), y: 100, scale: 1.2, flip: -1 },
      ],
      light: [halo(v, "orange-400"), { part: "light-shaft", x: v.move(70), y: 14, scale: 1, paint: "white" }],
      particles: [motes(v, "white"), { part: "dust", x: v.move(50), y: 96, scale: 1.2 }],
    },
  }),
};

/** Over its template, a Legendary adds 20 counted shapes at the least, to clear its floor (90). */
function setPiece(layers: Layers, rank: VsRank, accent: PaletteName): Layers {
  if (rank === "plain") return layers;
  return {
    ...layers,
    sky: [...layers.sky, { part: "stars", x: 50, y: 30, scale: 1.8 }],
    particles: [...layers.particles, { part: "motes", x: 50, y: 52, scale: 1, count: 4, spread: [30, 30], paint: accent }],
  };
}

function emblemOf(id: string): NonNullable<SceneRecipe["emblem"]> {
  return { x: hashId(id) % 2 === 0 ? EMBLEM_LEFT : EMBLEM_RIGHT, y: EMBLEM_TOP, size: EMBLEM_SIZE, rotate: 0 };
}

/** The placeholder scene of entry `id`: its template, varied by `hashId(id)`, family `classic`, all seven layers and its rank's set piece. */
export function vaingloriousSovereignsRecipe(id: string, template: VsTemplate, rank: VsRank, detail: VsDetail = {}): SceneRecipe {
  const drawn = TEMPLATES[template](varyFor(id), detail);
  return { family: "classic", sky: drawn.sky, light: drawn.light, emblem: emblemOf(id), layers: setPiece(drawn.layers, rank, drawn.light.paint) };
}

export const VAINGLORIOUS_SOVEREIGNS_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  VAINGLORIOUS_SOVEREIGNS_SCENE_CARDS.map(([id, template, rank, detail]) => [id, vaingloriousSovereignsRecipe(id, template, rank, detail)] as const),
);
