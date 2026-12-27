// R9249053: the scenes of the Battlegrounds cards that are new to the mode, one row each. A rewrite (`lookOf`) draws
// its original's picture and has no row. Every card stands in the same tavern (planks, casks, a hearth's light) and
// `hashId(id)` varies it; what the card is, its `subject`, is its own. Presentation only (CLAUDE.md rule 7).

import { hashId, round2, seededRandom } from "./hash.ts";
import type { SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";

/** Every brand-new Battlegrounds card with what it draws in the tavern, in card order. */
export const BATTLEGROUNDS_SCENE_CARDS: readonly (readonly [string, readonly ScenePlacement[]])[] = [
  // Neighborhood Watch: two neighbors on a bench behind one shield, a lantern between them.
  ["battlegrounds-005", [
    { part: "fence", x: 50, y: 78, scale: 1.3 },
    { part: "ink-person", x: 36, y: 66, scale: 1.3 },
    { part: "ink-person", x: 64, y: 66, scale: 1.3, flip: -1 },
    { part: "hex-shield", x: 50, y: 64, scale: 1.1 },
    { part: "lantern", x: 50, y: 40, scale: 1 },
  ]],
  // Nine-Lives Accountant: a cat at a desk, its ledger open, nine lives in coins.
  ["battlegrounds-014", [
    { part: "desk", x: 50, y: 78, scale: 1.4 },
    { part: "house-cat", x: 50, y: 54, scale: 1.5 },
    { part: "tome", x: 40, y: 70, scale: 0.9 },
    { part: "coin-stack", x: 68, y: 68, scale: 0.9 },
    { part: "coin-stack", x: 76, y: 70, scale: 0.8 },
    { part: "candle", x: 26, y: 62, scale: 0.9 },
  ]],
  // Group Project: four drones round one table, a single tome between them.
  ["battlegrounds-025", [
    { part: "table", x: 50, y: 78, scale: 1.4 },
    { part: "drone", x: 26, y: 54, scale: 1 },
    { part: "drone", x: 42, y: 46, scale: 0.9 },
    { part: "drone", x: 60, y: 46, scale: 0.9, flip: -1 },
    { part: "drone", x: 76, y: 54, scale: 1, flip: -1 },
    { part: "tome", x: 50, y: 68, scale: 1 },
  ]],
  // Version History: a robot before its own earlier selves, each fainter than the last.
  ["battlegrounds-026", [
    { part: "robot", x: 26, y: 58, scale: 0.8, fade: 0.35 },
    { part: "robot", x: 40, y: 60, scale: 1, fade: 0.6 },
    { part: "robot", x: 60, y: 62, scale: 1.4 },
    { part: "hourglass", x: 82, y: 70, scale: 0.8 },
  ]],
  // Coupon Clipper: someone at the counter, coupons fanned out beside the coins they saved.
  ["battlegrounds-027", [
    { part: "counter", x: 50, y: 80, scale: 1.3 },
    { part: "ink-person", x: 50, y: 54, scale: 1.5 },
    { part: "card-fan", x: 32, y: 66, scale: 0.9 },
    { part: "coin-stack", x: 70, y: 70, scale: 0.9 },
  ]],
  // Exchange Student: a traveler with a duffel under a line of flags.
  ["battlegrounds-028", [
    { part: "bunting", x: 50, y: 24, scale: 1.4 },
    { part: "ink-person", x: 48, y: 60, scale: 1.6 },
    { part: "duffel", x: 70, y: 76, scale: 1 },
    { part: "banner", x: 24, y: 56, scale: 1 },
  ]],
  // Litter Runt: the smallest hatchling at the edge of the nest, two smaller behind it.
  ["battlegrounds-039", [
    { part: "nest", x: 50, y: 76, scale: 1.4 },
    { part: "hatchling", x: 40, y: 60, scale: 1.4 },
    { part: "hatchling", x: 62, y: 66, scale: 0.8 },
    { part: "hatchling", x: 74, y: 68, scale: 0.7, flip: -1 },
    { part: "lantern", x: 22, y: 42, scale: 0.9 },
  ]],
  // Runt: one hatchling alone with a bowl.
  ["battlegrounds-039-1", [
    { part: "pan", x: 66, y: 78, scale: 0.9 },
    { part: "hatchling", x: 46, y: 62, scale: 1.5 },
    { part: "bone-hand", x: 78, y: 74, scale: 0.6 },
  ]],
  // Alpha's Understudy: a panther at a blackboard, a pup in front of it.
  ["battlegrounds-040", [
    { part: "blackboard", x: 62, y: 46, scale: 1.2 },
    { part: "panther", x: 42, y: 62, scale: 1.4 },
    { part: "hatchling", x: 74, y: 74, scale: 0.8, flip: -1 },
    { part: "stump", x: 26, y: 80, scale: 0.9 },
  ]],
  // Apex Committee: three beasts around one table, the minutes open between them.
  ["battlegrounds-041", [
    { part: "bear", x: 26, y: 56, scale: 1.2 },
    { part: "panther", x: 74, y: 56, scale: 1.2, flip: -1 },
    { part: "dragon", x: 50, y: 44, scale: 1.1 },
    { part: "wide-table", x: 50, y: 78, scale: 1.4 },
    { part: "tome", x: 50, y: 70, scale: 0.8 },
    { part: "candle", x: 34, y: 68, scale: 0.7 },
  ]],
  // Salvage Tug: a small ship at the dock, a wreck on its chain.
  ["battlegrounds-042", [
    { part: "dock-gantry", x: 30, y: 52, scale: 1.2 },
    { part: "wedge-fighter", x: 40, y: 60, scale: 1.3 },
    { part: "chain-length", x: 58, y: 62, scale: 1 },
    { part: "wreck", x: 74, y: 68, scale: 1.2 },
    { part: "crate", x: 20, y: 80, scale: 0.8 },
  ]],
  // Keel Layer: a frame ship on the stocks, an anvil and a hammer under it.
  ["battlegrounds-043", [
    { part: "frame-ship", x: 52, y: 50, scale: 1.5 },
    { part: "welding-arm", x: 76, y: 54, scale: 1.1, flip: -1 },
    { part: "anvil", x: 34, y: 78, scale: 1 },
    { part: "hammer", x: 46, y: 74, scale: 0.8 },
    { part: "sparks", x: 66, y: 62, scale: 0.9 },
    { part: "ink-person", x: 24, y: 66, scale: 1.1 },
  ]],
  // Surprise Audit: a lamp over one desk, a stamp's seal on the open ledger, the visitor behind it.
  ["battlegrounds-061", [
    { part: "ink-person", x: 50, y: 48, scale: 1.4 },
    { part: "desk", x: 50, y: 74, scale: 1.5 },
    { part: "tome", x: 40, y: 64, scale: 1 },
    { part: "ink-seal", x: 62, y: 62, scale: 0.8 },
    { part: "scales", x: 76, y: 60, scale: 0.9 },
  ]],
  // Insurance Fraud: a barn alight, its owner holding the papers.
  ["battlegrounds-062", [
    { part: "barn", x: 64, y: 54, scale: 1.3 },
    { part: "flames", x: 64, y: 44, scale: 1.2 },
    { part: "ink-person", x: 30, y: 64, scale: 1.3 },
    { part: "pages", x: 40, y: 58, scale: 0.8 },
    { part: "coin-stack", x: 20, y: 82, scale: 0.8 },
  ]],
  // Motion Sensor: one red eye over the door, a cone of light under it.
  ["battlegrounds-063", [
    { part: "arch", x: 50, y: 62, scale: 1.4 },
    { part: "light-cone", x: 50, y: 56, scale: 1.2 },
    { part: "eye-drone", x: 50, y: 32, scale: 1.1 },
    { part: "alarm-light", x: 74, y: 38, scale: 0.8 },
    { part: "house-cat", x: 56, y: 80, scale: 0.8 },
  ]],
  // Frequent Buyer Card: five cards on the counter, the last one shining.
  ["battlegrounds-064", [
    { part: "counter", x: 50, y: 80, scale: 1.3 },
    { part: "card", x: 26, y: 58, scale: 0.8 },
    { part: "card", x: 38, y: 56, scale: 0.8 },
    { part: "card", x: 50, y: 55, scale: 0.8 },
    { part: "card", x: 62, y: 56, scale: 0.8 },
    { part: "card-frame", x: 76, y: 54, scale: 1.1 },
    { part: "ink-seal", x: 76, y: 54, scale: 0.6 },
  ]],
  // Rain Check: rain past the awning, a ticket and a cup left on the bench.
  ["battlegrounds-065", [
    { part: "cloud", x: 50, y: 28, scale: 1.3 },
    { part: "rain", x: 50, y: 44, scale: 1.3 },
    { part: "awning", x: 50, y: 50, scale: 1.3 },
    { part: "bench", x: 50, y: 80, scale: 1.2 },
    { part: "cup", x: 34, y: 70, scale: 0.8 },
    { part: "card", x: 62, y: 70, scale: 0.9 },
  ]],
];

/** Salts the stream that varies a tavern, so it shares no draw with the scene's own (scene.ts `SCENE_SALT`). */
const TAVERN_SALT = 0x92490001;
/** How far a placement strays from its place in the tavern, in the box's 100 units, either way. */
const STRAY = 5;
/** Where the emblem stands: the box's upper corners, inside the band every face's window shows. */
const EMBLEM = { left: 18, right: 82, y: 28, size: 5 } as const;

function tavern(id: string, subject: readonly ScenePlacement[]): Readonly<Record<SceneLayer, readonly ScenePlacement[]>> {
  const rng = seededRandom((hashId(id) ^ TAVERN_SALT) >>> 0);
  const near = (at: number): number => round2(at + (rng() * 2 - 1) * STRAY);
  const side = rng() < 0.5 ? 1 : -1;
  return {
    sky: [{ part: "lantern-string", x: 50, y: near(12), scale: 1.2 }],
    far: [
      { part: "hearth", x: near(side === 1 ? 18 : 82), y: 74, scale: 1.1 },
      { part: "window", x: near(side === 1 ? 82 : 18), y: 40, scale: 1 },
    ],
    mid: [
      { part: "plank-rug", x: 50, y: 92, scale: 1.3 },
      { part: "barrel", x: near(side === 1 ? 78 : 22), y: 80, scale: 1, flip: side },
    ],
    subject,
    near: [{ part: "crate", x: near(side === 1 ? 18 : 82), y: 93, scale: 0.9 }],
    light: [
      { part: "halo", x: near(50), y: near(54), scale: 2, paint: "orange-400" },
      { part: "lantern", x: near(side === 1 ? 84 : 16), y: 26, scale: 0.9 },
    ],
    particles: [{ part: "embers", x: 50, y: 50, scale: 1.2, spread: [18, 14] }],
  };
}

/** Every brand-new Battlegrounds card's scene, by id. */
export const BATTLEGROUNDS_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  BATTLEGROUNDS_SCENE_CARDS.map(([id, subject]) => [
    id,
    {
      family: "classic",
      sky: ["wood-900", "wood-700"],
      light: { x: 50, y: 50, r: 36, paint: "orange-400", opacity: 0.32 },
      emblem: { x: hashId(id) % 2 === 0 ? EMBLEM.left : EMBLEM.right, y: EMBLEM.y, size: EMBLEM.size, rotate: 0 },
      layers: tavern(id, subject),
    } satisfies SceneRecipe,
  ]),
);
