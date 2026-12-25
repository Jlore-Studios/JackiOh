// R9249053: the scenes of the Battlegrounds cards that are new to the mode, one row each. A rewrite (`lookOf`) draws
// its original's picture and has no row. Every card stands in the same tavern (planks, casks, a hearth's light) and
// `hashId(id)` varies it; what the card is, its `subject`, is its own. Presentation only (CLAUDE.md rule 7).

import { hashId, round2, seededRandom } from "./hash.ts";
import type { SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";

/** Every brand-new Battlegrounds card with what it draws in the tavern, in card order. */
export const BATTLEGROUNDS_SCENE_CARDS: readonly (readonly [string, readonly ScenePlacement[]])[] = [];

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
