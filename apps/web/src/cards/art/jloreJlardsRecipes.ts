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
  // Baby Witch: a small figure in a hat too big for her, a cauldron and a piglet in the smoke.
  ["jlorejlards-028", [
    { part: "smoke", x: 60, y: 46, scale: 1.3 },
    { part: "ink-person", x: 36, y: 62, scale: 1.3 },
    { part: "hat", x: 36, y: 44, scale: 1.1 },
    { part: "cauldron", x: 64, y: 72, scale: 1.4 },
    { part: "boar", x: 64, y: 50, scale: 0.8 },
  ]],
  // Mother Witch: a tall one over a great cauldron, a hand of cards half turned to pigs.
  ["jlorejlards-029", [
    { part: "moon", x: 70, y: 28, scale: 1.2 },
    { part: "ink-person", x: 50, y: 52, scale: 1.9 },
    { part: "cauldron", x: 50, y: 80, scale: 1.6 },
    { part: "card-fan", x: 24, y: 66, scale: 1.1 },
    { part: "boar", x: 78, y: 70, scale: 1 },
    { part: "flames", x: 50, y: 92, scale: 1 },
  ]],
  // Cult Recruiter: a smiling figure at a folding table, cookies and a stack of pamphlets.
  ["jlorejlards-030", [
    { part: "table", x: 50, y: 82, scale: 1.4 },
    { part: "ink-person", x: 50, y: 54, scale: 1.6 },
    { part: "pancakes", x: 32, y: 70, scale: 0.9 },
    { part: "pages", x: 68, y: 68, scale: 1.1 },
    { part: "banner", x: 80, y: 44, scale: 1 },
  ]],
  // Cult Leader: a hooded figure on a throne of crates, hands out, the crowd's coins flowing in.
  ["jlorejlards-031", [
    { part: "rune-circle", x: 50, y: 46, scale: 1.7 },
    { part: "throne", x: 50, y: 60, scale: 1.6 },
    { part: "ink-person", x: 50, y: 54, scale: 1.5 },
    { part: "candle", x: 26, y: 64, scale: 1 },
    { part: "candle", x: 74, y: 64, scale: 1 },
    { part: "coin-stack", x: 30, y: 82, scale: 1 },
    { part: "coin-stack", x: 70, y: 82, scale: 1 },
    { part: "crowd", x: 50, y: 92, scale: 1.3 },
  ]],
  // Kwzki Cultist: three of the same robed figure in a row, one candle each.
  ["jlorejlards-032", [
    { part: "ink-person", x: 26, y: 62, scale: 1.3 },
    { part: "ink-person", x: 50, y: 58, scale: 1.6 },
    { part: "ink-person", x: 74, y: 62, scale: 1.3 },
    { part: "candle", x: 38, y: 78, scale: 0.9 },
    { part: "candle", x: 62, y: 78, scale: 0.9 },
    { part: "rune", x: 50, y: 30, scale: 1.1 },
  ]],
  // Harbinger: a bell-ringer on a standing stone, a crow with a letter.
  ["jlorejlards-033", [
    { part: "eclipse", x: 60, y: 32, scale: 1.3 },
    { part: "standing-stone", x: 50, y: 80, scale: 1.4 },
    { part: "ink-person", x: 46, y: 54, scale: 1.5 },
    { part: "temple-bell", x: 70, y: 52, scale: 1.1 },
    { part: "crow", x: 26, y: 42, scale: 1.1 },
  ]],
  // Tilted Towers: two towers leaning on each other over rubble and dust, cranes building them back.
  ["jlorejlards-034", [
    { part: "dust-cloud", x: 50, y: 86, scale: 1.4 },
    { part: "tower", x: 36, y: 54, scale: 1.6 },
    { part: "skyline", x: 56, y: 48, scale: 1.3 },
    { part: "tower-crane", x: 74, y: 54, scale: 1.4 },
    { part: "debris", x: 50, y: 78, scale: 1.2 },
  ]],
  // Midnight Raid: a gloved hand in a lit strongbox, a sack by it and the moon behind.
  ["jlorejlards-035", [
    { part: "moon", x: 74, y: 28, scale: 1.2 },
    { part: "treasure-chest", x: 50, y: 68, scale: 1.6 },
    { part: "gloved-hand", x: 46, y: 48, scale: 1.3 },
    { part: "sack", x: 24, y: 72, scale: 1.2 },
    { part: "lantern", x: 78, y: 68, scale: 1 },
  ]],
  // Ambush Bid: a paddle and a gavel over a parcel, eyes in the dark behind the counter.
  ["jlorejlards-036", [
    { part: "counter", x: 50, y: 84, scale: 1.3 },
    { part: "parcel", x: 50, y: 64, scale: 1.4 },
    { part: "hammer", x: 72, y: 54, scale: 1.3 },
    { part: "eye", x: 24, y: 44, scale: 0.9 },
    { part: "eye", x: 36, y: 42, scale: 0.9 },
    { part: "playing-card", x: 24, y: 72, scale: 1 },
  ]],
  // Clipped Wings: a caged bird, cut feathers and shears under a price board.
  ["jlorejlards-037", [
    { part: "cell-bars", x: 50, y: 50, scale: 1.6 },
    { part: "bird", x: 50, y: 52, scale: 1.2 },
    { part: "blade", x: 28, y: 72, scale: 1.2 },
    { part: "leaves", x: 70, y: 76, scale: 1.1 },
    { part: "boar", x: 78, y: 60, scale: 0.8 },
  ]],
  // Temple Marketplace: a temple front with a stall on each step and offerings before it.
  ["jlorejlards-038", [
    { part: "sun-disc", x: 50, y: 30, scale: 1.3 },
    { part: "temple", x: 50, y: 54, scale: 1.8 },
    { part: "market-stall", x: 24, y: 74, scale: 1.1 },
    { part: "market-stall", x: 76, y: 74, scale: 1.1 },
    { part: "incense", x: 50, y: 82, scale: 1 },
    { part: "coin-stack", x: 50, y: 92, scale: 0.9 },
  ]],
  // Prophesized Jlore: one vast coin in the sky like an eclipse, a city and its people under it.
  ["jlorejlards-039", [
    { part: "god-rays", x: 50, y: 34, scale: 1.6 },
    { part: "halo", x: 50, y: 38, scale: 2 },
    { part: "coin", x: 50, y: 40, scale: 2.3 },
    { part: "crown", x: 50, y: 16, scale: 1.1 },
    { part: "skyline", x: 50, y: 74, scale: 1.5 },
    { part: "statue", x: 26, y: 72, scale: 1.1 },
    { part: "statue", x: 74, y: 72, scale: 1.1 },
    { part: "banner", x: 12, y: 60, scale: 1 },
    { part: "banner", x: 88, y: 60, scale: 1 },
    { part: "candle", x: 38, y: 84, scale: 0.9 },
    { part: "candle", x: 62, y: 84, scale: 0.9 },
    { part: "crowd", x: 50, y: 92, scale: 1.4 },
  ]],
  // The Unconcerned Lion: a big cat asleep on the counter, an unpaid bill under its paw.
  ["jlorejlards-040", [
    { part: "boards", x: 50, y: 86, scale: 1.4 },
    { part: "panther", x: 50, y: 62, scale: 2 },
    { part: "sun-disc", x: 50, y: 44, scale: 1.3 },
    { part: "scroll", x: 28, y: 78, scale: 1 },
    { part: "spiky-pillow", x: 74, y: 76, scale: 1 },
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
