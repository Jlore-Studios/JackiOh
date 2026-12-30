// The scenes of Jlore Jlards' own cards (SPEC §8.20), one row each. Every card stands in the same market (a stall, an
// awning, crates of stock, a price board) and `hashId(id)` varies it; what the card is, its `subject`, is its own.
// Presentation only (CLAUDE.md rule 7).

import { hashId, round2, seededRandom } from "./hash.ts";
import type { SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";

/** Every card of the set with what it puts on the market's counter, in card order. */
export const JLORE_JLARDS_SCENE_CARDS: readonly (readonly [string, readonly ScenePlacement[]])[] = [
  // Copper: a lone coin on the counter, a small sack beside it.
  ["jlorejlards-001", [
    { part: "counter", x: 50, y: 80, scale: 1.3 },
    { part: "coin", x: 50, y: 58, scale: 1.7, paint: "orange-400" },
    { part: "sack", x: 28, y: 70, scale: 0.8 },
    { part: "coin", x: 70, y: 70, scale: 0.6, paint: "orange-400" },
  ]],
  // Silver: two leaning stacks on a pair of scales.
  ["jlorejlards-002", [
    { part: "counter", x: 50, y: 82, scale: 1.3 },
    { part: "scales", x: 50, y: 58, scale: 1.4 },
    { part: "coin-stack", x: 26, y: 70, scale: 1.1 },
    { part: "coin-stack", x: 75, y: 70, scale: 1.1 },
  ]],
  // Gold: an open chest that lights the stall.
  ["jlorejlards-003", [
    { part: "halo", x: 50, y: 56, scale: 1.6 },
    { part: "treasure-chest", x: 50, y: 62, scale: 1.7 },
    { part: "coin-stack", x: 24, y: 74, scale: 1 },
    { part: "coin-stack", x: 78, y: 74, scale: 1 },
    { part: "coin", x: 50, y: 40, scale: 0.8 },
  ]],
  // Diamonds: cut stones under glass, a rope in front of them.
  ["jlorejlards-004", [
    { part: "pedestal", x: 50, y: 80, scale: 1.2 },
    { part: "glass-case", x: 50, y: 56, scale: 1.6 },
    { part: "gems", x: 50, y: 58, scale: 1.4 },
    { part: "crystal", x: 26, y: 72, scale: 0.8 },
    { part: "rope-cordon", x: 50, y: 88, scale: 1.2 },
  ]],
  // Tix: a torn stub on the counter, the gate it opens behind it.
  ["jlorejlards-005", [
    { part: "gate", x: 50, y: 56, scale: 1.3 },
    { part: "counter", x: 50, y: 84, scale: 1.2 },
    { part: "ticket-stub", x: 50, y: 64, scale: 1.7 },
    { part: "ticket-stub", x: 72, y: 74, scale: 0.8 },
  ]],
  // Robux: chips poured out of a blocky vending machine.
  ["jlorejlards-006", [
    { part: "vending-machine", x: 34, y: 58, scale: 1.4 },
    { part: "credit-chips", x: 66, y: 68, scale: 1.5 },
    { part: "credit-chip", x: 60, y: 48, scale: 1.1 },
    { part: "pixels", x: 72, y: 40, scale: 1.1 },
  ]],
  // Jlore: one coin on a throne, a crown above it and a crowd before it.
  ["jlorejlards-007", [
    { part: "sun-disc", x: 50, y: 48, scale: 1.4 },
    { part: "throne", x: 50, y: 62, scale: 1.5 },
    { part: "coin", x: 50, y: 56, scale: 1.4 },
    { part: "crown", x: 50, y: 34, scale: 1 },
    { part: "crowd", x: 50, y: 88, scale: 1.2 },
  ]],
  // Novice Acolyte: a small robed figure with a book too big for them and a candle.
  ["jlorejlards-008", [
    { part: "altar", x: 66, y: 74, scale: 1.1 },
    { part: "ink-person", x: 40, y: 62, scale: 1.6 },
    { part: "tome", x: 52, y: 70, scale: 1 },
    { part: "candle", x: 68, y: 56, scale: 1 },
    { part: "candle", x: 78, y: 60, scale: 0.8 },
  ]],
  // Perish Priest: a mourner at a lectern between two headstones, a bell over them.
  ["jlorejlards-009", [
    { part: "bell", x: 50, y: 30, scale: 1 },
    { part: "tombstone", x: 24, y: 70, scale: 1.2 },
    { part: "tombstone", x: 78, y: 70, scale: 1.2 },
    { part: "ink-person", x: 50, y: 58, scale: 1.6 },
    { part: "lectern", x: 50, y: 78, scale: 1.1 },
  ]],
  // Prophet Injection: a syringe of something that glows, vials by it, an eye watching.
  ["jlorejlards-010", [
    { part: "table", x: 50, y: 84, scale: 1.2 },
    { part: "eye", x: 50, y: 36, scale: 1.1 },
    { part: "syringe", x: 50, y: 62, scale: 1.7 },
    { part: "vial", x: 24, y: 72, scale: 1 },
    { part: "vial", x: 76, y: 72, scale: 1 },
  ]],
  // Mythmaker: a writer at a desk, the page they fill growing wings.
  ["jlorejlards-011", [
    { part: "bookcase", x: 74, y: 54, scale: 1.2 },
    { part: "ink-person", x: 38, y: 58, scale: 1.5 },
    { part: "desk", x: 46, y: 80, scale: 1.4 },
    { part: "quill", x: 58, y: 62, scale: 1.1 },
    { part: "pages", x: 62, y: 40, scale: 1.2 },
  ]],
  // Pomegranate: one split fruit in a bowl of light, its seeds spilled.
  ["jlorejlards-012", [
    { part: "halo", x: 50, y: 58, scale: 1.4, paint: "red-500" },
    { part: "table", x: 50, y: 84, scale: 1.2 },
    { part: "berry", x: 50, y: 60, scale: 2 },
    { part: "gems", x: 72, y: 74, scale: 0.8, paint: "red-500" },
    { part: "knife", x: 28, y: 74, scale: 1 },
  ]],
  // Cursed Pig: a tusked pig over a rune, coins in its teeth, smoke behind it.
  ["jlorejlards-013", [
    { part: "smoke", x: 50, y: 44, scale: 1.5 },
    { part: "rune-circle", x: 50, y: 78, scale: 1.4 },
    { part: "boar", x: 50, y: 60, scale: 1.7 },
    { part: "coin", x: 74, y: 70, scale: 0.8 },
    { part: "coin", x: 26, y: 76, scale: 0.6 },
  ]],
];

/** Salts the stream that varies a market, so it shares no draw with the scene's own (scene.ts `SCENE_SALT`). */
const MARKET_SALT = 0x10370001;
/** How far a placement strays from its place in the market, in the box's 100 units, either way. */
const STRAY = 5;
/** Where the emblem stands: the box's upper corners, inside the band every face's window shows. */
const EMBLEM = { left: 18, right: 82, y: 28, size: 5 } as const;

function market(id: string, subject: readonly ScenePlacement[]): Readonly<Record<SceneLayer, readonly ScenePlacement[]>> {
  const rng = seededRandom((hashId(id) ^ MARKET_SALT) >>> 0);
  const near = (at: number): number => round2(at + (rng() * 2 - 1) * STRAY);
  const side = rng() < 0.5 ? 1 : -1;
  return {
    sky: [{ part: "bunting", x: 50, y: near(12), scale: 1.2 }],
    far: [
      { part: "market-stall", x: near(side === 1 ? 20 : 80), y: 58, scale: 1.2 },
      { part: "price-bars", x: near(side === 1 ? 82 : 18), y: 40, scale: 0.9 },
    ],
    mid: [
      { part: "awning", x: near(50), y: 24, scale: 1.2 },
      { part: "crate-big", x: near(side === 1 ? 82 : 18), y: 82, scale: 0.9, flip: side },
    ],
    subject,
    near: [{ part: "basket", x: near(side === 1 ? 16 : 84), y: 92, scale: 0.9 }],
    light: [
      { part: "halo", x: near(50), y: near(54), scale: 1.9, paint: "orange-400" },
      { part: "paper-lantern", x: near(side === 1 ? 86 : 14), y: 24, scale: 0.9 },
    ],
    particles: [{ part: "motes", x: 50, y: 50, scale: 1.2, spread: [18, 14] }],
  };
}

/** Every card of the set's scene, by id. */
export const JLORE_JLARDS_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  JLORE_JLARDS_SCENE_CARDS.map(([id, subject]) => [
    id,
    {
      family: "classic",
      sky: ["wood-900", "wood-700"],
      light: { x: 50, y: 50, r: 36, paint: "orange-400", opacity: 0.32 },
      emblem: { x: hashId(id) % 2 === 0 ? EMBLEM.left : EMBLEM.right, y: EMBLEM.y, size: EMBLEM.size, rotate: 0 },
      layers: market(id, subject),
    } satisfies SceneRecipe,
  ]),
);
