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
