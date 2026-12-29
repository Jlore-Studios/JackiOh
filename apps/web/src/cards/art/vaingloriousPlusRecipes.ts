// R5865552: the Vainglorious+ set's placeholder art, one scene recipe per entry, drawn through the procedural painter as
// Vainglorious's are (vaingloriousRecipes.ts, ART.md): the arena's shop, lanes, spells, field and ward, each with a subject
// of its own in place of the template's, a figure among them where the card is a person. A Legendary or Mythic keeps the
// template's set piece, which clears its floor (R3331001). Nothing turns and nothing is gold (Radiant's). The table runs in
// card order, tokens after their card.

import type { FigureRecipe, ScenePlacement, SceneRecipe } from "./scene.ts";
import { vaingloriousRecipe, type VgRank, type VgTemplate } from "./vaingloriousRecipes.ts";

export const VAINGLORIOUS_PLUS_PREFIX = "vaingloriousplus-";

/** An entry's scene: the template it stands in, the set piece its printed rarity draws, and its own subject. */
export type VgPlusScene = {
  readonly id: string;
  readonly template: VgTemplate;
  readonly rank: VgRank;
  readonly figure?: FigureRecipe;
  readonly subject: readonly ScenePlacement[];
};

export const VAINGLORIOUS_PLUS_SCENES: readonly VgPlusScene[] = [
  // Ozo: a ringleader dashes down the lane behind his bladed hoop.
  {
    id: "vaingloriousplus-001",
    template: "hero",
    rank: "legendary",
    figure: { x: 48, y: 84, scale: 0.95, pose: "pose-run", look: { head: "head-ape", hair: "headband", outfit: "outfit-sleeveless", item: "item-twin-blades", skin: "wood-600", cloth: "red-600" } },
    subject: [
      { part: "ring-arc", x: 62, y: 70, scale: 1.6, paint: "cyan-400" },
      { part: "speed-streaks", x: 34, y: 72, scale: 1.2 },
    ],
  },
  // Bo Knows Vainglorious: a coach points at the one right card in a fan of them.
  {
    id: "vaingloriousplus-002",
    template: "spell",
    rank: "mythic",
    figure: { x: 42, y: 84, scale: 0.95, pose: "pose-point", look: { head: "head-human", hair: "headset", outfit: "outfit-hoodie", item: "item-card", skin: "red-300", cloth: "blue-700" } },
    subject: [
      { part: "card-fan", x: 68, y: 56, scale: 1.8, paint: "blue-600" },
      { part: "hologram", x: 74, y: 74, scale: 1 },
      { part: "closed-tome", x: 24, y: 86, scale: 1 },
    ],
  },
  // Skye: a pilot lets fly from the seat of her small mech.
  {
    id: "vaingloriousplus-003",
    template: "hero",
    rank: "plain",
    figure: { x: 50, y: 66, scale: 0.55, pose: "pose-cast", look: { head: "head-human", hair: "goggles", outfit: "outfit-flightsuit", item: null, skin: "red-300", cloth: "sky-400" } },
    subject: [
      { part: "mech", x: 50, y: 80, scale: 1.4, paint: "cyan-400" },
      { part: "missiles", x: 74, y: 56, scale: 1 },
    ],
  },
  // Roll Lock: River: two dice roll down the river past the lanes.
  {
    id: "vaingloriousplus-004",
    template: "field",
    rank: "plain",
    subject: [
      { part: "water", x: 50, y: 84, scale: 1.4, paint: "blue-600" },
      { part: "dice", x: 50, y: 74, scale: 3.4, paint: "slate-100" },
      { part: "splinters", x: 68, y: 76, scale: 1 },
    ],
  },
  // River Loser: a player slumps on the riverbank, a coin in the air.
  {
    id: "vaingloriousplus-004-1",
    template: "hero",
    rank: "legendary",
    figure: { x: 48, y: 84, scale: 0.9, pose: "pose-sit", look: { head: "head-human", hair: "hair-spiky", outfit: "outfit-hoodie", item: "item-phone", skin: "red-300", cloth: "red-600" } },
    subject: [
      { part: "water", x: 50, y: 92, scale: 1.3, paint: "blue-600" },
      { part: "coin", x: 66, y: 48, scale: 1.3, paint: "slate-400" },
    ],
  },
  // River Mobile Loser: a player thumbs a phone by the river, three miners behind.
  {
    id: "vaingloriousplus-004-2",
    template: "hero",
    rank: "legendary",
    figure: { x: 50, y: 84, scale: 0.9, pose: "pose-hold", look: { head: "head-human", hair: "headphones", outfit: "outfit-jacket", item: "item-phone", skin: "red-300", cloth: "green-700" } },
    subject: [
      { part: "water", x: 50, y: 92, scale: 1.3, paint: "blue-600" },
      { part: "ore-chunk", x: 72, y: 78, scale: 1.1, paint: "cyan-400" },
      { part: "pickaxe", x: 28, y: 78, scale: 1 },
    ],
  },
  // Mr. Vamos: a racer in shades waves from beside his machine.
  {
    id: "vaingloriousplus-005",
    template: "hero",
    rank: "legendary",
    figure: { x: 40, y: 84, scale: 0.95, pose: "pose-raise", look: { head: "head-human", hair: "shades", outfit: "outfit-suit", item: "item-key", skin: "red-300", cloth: "white" } },
    subject: [
      { part: "motorbike", x: 66, y: 84, scale: 1.3, paint: "red-600" },
      { part: "range-flags", x: 28, y: 70, scale: 1 },
    ],
  },
  // Vamos Machine: a racing machine waits in the brush with its lamp lit.
  {
    id: "vaingloriousplus-006",
    template: "trap",
    rank: "plain",
    subject: [
      { part: "motorbike", x: 50, y: 80, scale: 1.8, paint: "red-600" },
      { part: "light-cone", x: 68, y: 66, scale: 1, paint: "orange-400" },
      { part: "steam", x: 26, y: 74, scale: 1 },
    ],
  },
  // Clove: a scout walks out of a wall of smoke.
  {
    id: "vaingloriousplus-007",
    template: "hero",
    rank: "plain",
    figure: { x: 50, y: 84, scale: 0.9, pose: "pose-guard", look: { head: "head-human", hair: "beanie", outfit: "outfit-vest", item: "item-blaster", skin: "wood-600", cloth: "violet-700" } },
    subject: [
      { part: "smoke-billow", x: 28, y: 72, scale: 1.5, paint: "slate-400" },
      { part: "smoke-billow", x: 76, y: 74, scale: 1.3, paint: "slate-400" },
    ],
  },
  // Brim Stoner: a fire caller points a flare over burning smoke.
  {
    id: "vaingloriousplus-008",
    template: "hero",
    rank: "plain",
    figure: { x: 48, y: 84, scale: 0.9, pose: "pose-point", look: { head: "head-human", hair: "beard", outfit: "outfit-coat", item: "item-torch", skin: "red-300", cloth: "orange-400" } },
    subject: [
      { part: "smoke-billow", x: 74, y: 70, scale: 1.4, paint: "slate-700" },
      { part: "flames", x: 72, y: 82, scale: 1.3 },
      { part: "flame", x: 28, y: 82, scale: 1 },
    ],
  },
  // DC Kitten: a kitten sits on a heart-shaped bomb.
  {
    id: "vaingloriousplus-009",
    template: "hero",
    rank: "plain",
    subject: [
      { part: "heart-bomb", x: 56, y: 84, scale: 1.6, paint: "red-500" },
      { part: "ink-hearts", x: 50, y: 48, scale: 1, paint: "red-400" },
      { part: "cat", x: 34, y: 86, scale: 2.6, paint: "orange-400" },
    ],
  },
  // Fufuka: a warm glow lifts a fallen soldier back up.
  {
    id: "vaingloriousplus-010",
    template: "spell",
    rank: "plain",
    subject: [
      { part: "heal-glow", x: 50, y: 66, scale: 1.6, paint: "lime-400" },
      { part: "soldier-fallen", x: 30, y: 86, scale: 2.2 },
      { part: "soldier", x: 60, y: 82, scale: 3, paint: "blue-700", fade: 0.8 },
      { part: "ring-arc", x: 56, y: 70, scale: 1.4, paint: "lime-400" },
    ],
  },
  // Jafka: a calm rider raises an umbrella-lance among poison petals.
  {
    id: "vaingloriousplus-011",
    template: "hero",
    rank: "legendary",
    figure: { x: 46, y: 84, scale: 1, pose: "pose-raise", look: { head: "head-human", hair: "hair-long", outfit: "outfit-gown", item: "item-lance", skin: "red-300", cloth: "violet-700" } },
    subject: [
      { part: "petals", x: 50, y: 56, scale: 1.4, paint: "violet-300" },
      { part: "beast", x: 72, y: 82, scale: 1.1, paint: "violet-700" },
      { part: "vial", x: 26, y: 84, scale: 1, paint: "lime-400" },
    ],
  },
  // Midnight Tumulation: a disciple casts violet darts by a midnight grave mound.
  {
    id: "vaingloriousplus-012",
    template: "hero",
    rank: "plain",
    figure: { x: 46, y: 84, scale: 0.9, pose: "pose-cast", look: { head: "head-human", hair: "hood", outfit: "outfit-robe", item: "item-venom-blade", skin: "red-300", cloth: "slate-800" } },
    subject: [
      { part: "grave-mound", x: 72, y: 84, scale: 1.2, paint: "slate-700" },
      { part: "magic-bolt", x: 68, y: 58, scale: 1.2, paint: "purple-400" },
      { part: "candle", x: 26, y: 86, scale: 1 },
    ],
  },
  // Soul Mirror: a soldier faces its own pale copy in a tall mirror.
  {
    id: "vaingloriousplus-013",
    template: "spell",
    rank: "plain",
    subject: [
      { part: "mirror", x: 50, y: 78, scale: 2, paint: "violet-300" },
      { part: "soldier", x: 24, y: 84, scale: 2.8, paint: "blue-700" },
      { part: "soldier", x: 76, y: 84, scale: 2.8, flip: -1, paint: "violet-300", fade: 0.6 },
    ],
  },
  // J-lease V-Vain EX-plorer: an explorer unrolls a map before a ruined arch.
  {
    id: "vaingloriousplus-014",
    template: "hero",
    rank: "legendary",
    figure: { x: 48, y: 84, scale: 0.95, pose: "pose-hold", look: { head: "head-human", hair: "hat-brim", outfit: "outfit-travel-cloak", item: "item-map", skin: "red-300", cloth: "brass-800" } },
    subject: [
      { part: "ruin-wall", x: 74, y: 82, scale: 1.3, paint: "stone-500" },
      { part: "map", x: 28, y: 86, scale: 1.2, paint: "slate-100" },
      { part: "taper", x: 64, y: 88, scale: 1 },
    ],
  },
  // Jel Japo: a smuggler slides a crate of cards over the counter.
  {
    id: "vaingloriousplus-015",
    template: "shop",
    rank: "plain",
    figure: { x: 42, y: 84, scale: 0.9, pose: "pose-hold", look: { head: "head-human", hair: "fedora", outfit: "outfit-greatcoat", item: "item-card", skin: "red-300", cloth: "slate-800" } },
    subject: [
      { part: "duffel", x: 72, y: 80, scale: 1.2, paint: "slate-700" },
      { part: "playing-card", x: 66, y: 70, scale: 1.4, count: 3, spread: [6, 4], paint: "red-600" },
    ],
  },
  // Wastes Titan: a titan of scrap walks out of the dust, relics in tow.
  {
    id: "vaingloriousplus-016",
    template: "field",
    rank: "legendary",
    subject: [
      { part: "scrap-golem", x: 50, y: 82, scale: 2.1, paint: "stone-500" },
      { part: "dust-cloud", x: 26, y: 84, scale: 1.4, paint: "brass-600" },
      { part: "wreckage", x: 78, y: 86, scale: 1.2, paint: "slate-700" },
    ],
  },
  // Itembin Oomen: a hauler tips a cart of items onto the counter.
  {
    id: "vaingloriousplus-017",
    template: "shop",
    rank: "plain",
    figure: { x: 38, y: 84, scale: 0.9, pose: "pose-lift", look: { head: "head-human", hair: "cap-feather", outfit: "outfit-apron", item: "item-sack", skin: "red-300", cloth: "green-700" } },
    subject: [
      { part: "cart", x: 70, y: 84, scale: 1.3, paint: "wood-700" },
      { part: "shield", x: 72, y: 68, scale: 1, paint: "blue-600" },
      { part: "blade", x: 62, y: 68, scale: 1, paint: "red-500" },
    ],
  },
  // Jufufu: a round cat rolls to its feet with fists up.
  {
    id: "vaingloriousplus-018",
    template: "hero",
    rank: "plain",
    figure: { x: 50, y: 84, scale: 1, pose: "pose-flex", look: { head: "head-felinor", hair: "sweatband", outfit: "outfit-sleeveless", item: null, skin: "orange-400", cloth: "red-600" } },
    subject: [
      { part: "dust-cloud", x: 28, y: 86, scale: 1.2, paint: "slate-100" },
      { part: "burst", x: 66, y: 60, scale: 1.1, paint: "orange-400" },
    ],
  },
  // F2Per: a player opens an empty purse under a free banner.
  {
    id: "vaingloriousplus-019",
    template: "shop",
    rank: "plain",
    figure: { x: 46, y: 84, scale: 0.9, pose: "pose-spread", look: { head: "head-human", hair: "bucket-hat", outfit: "outfit-patched", item: "item-purse", skin: "red-300", cloth: "stone-500" } },
    subject: [
      { part: "gift", x: 70, y: 80, scale: 1.3, paint: "green-500" },
      { part: "sack", x: 26, y: 84, scale: 1, paint: "brass-600" },
    ],
  },
  // Counter Spell+: a ward turns a bolt back the way it came.
  {
    id: "vaingloriousplus-020",
    template: "trap",
    rank: "plain",
    subject: [
      { part: "hex-shield", x: 50, y: 64, scale: 1.8, paint: "cyan-400" },
      { part: "magic-bolt", x: 74, y: 50, scale: 1.2, paint: "red-400" },
      { part: "magic-bolt", x: 28, y: 54, scale: 1.2, flip: -1, paint: "cyan-400" },
    ],
  },
  // Go Big or Go Home: a coin spins over a roulette wheel between a prize and a drop.
  {
    id: "vaingloriousplus-021",
    template: "spell",
    rank: "mythic",
    subject: [
      { part: "roulette", x: 50, y: 80, scale: 2, paint: "red-600" },
      { part: "coin", x: 50, y: 42, scale: 3.4, paint: "slate-400" },
      { part: "coins", x: 24, y: 84, scale: 1.1 },
      { part: "chest", x: 78, y: 82, scale: 1.1, paint: "red-600" },
    ],
  },
  // The Otherworld's Champions: three shapes stand in a portal between worlds.
  {
    id: "vaingloriousplus-022",
    template: "spell",
    rank: "legendary",
    subject: [
      { part: "portal", x: 50, y: 66, scale: 2.1, paint: "jade-400" },
      { part: "worm", x: 24, y: 88, scale: 4, paint: "green-500" },
      { part: "beast", x: 50, y: 88, scale: 1.6, paint: "green-700" },
      { part: "maw", x: 76, y: 82, scale: 1.2, paint: "violet-700" },
    ],
  },
  // Worldspine Wurm: a wurm as long as a wall rears over the towers.
  {
    id: "vaingloriousplus-022-1",
    template: "hero",
    rank: "legendary",
    subject: [
      { part: "dragon", x: 50, y: 86, scale: 1.3, paint: "green-700" },
      { part: "worm", x: 22, y: 92, scale: 4, paint: "green-500" },
      { part: "worm", x: 80, y: 92, scale: 4, flip: -1, paint: "green-500" },
    ],
  },
  // Green Wurm: a green wurm bursts out of the lane.
  {
    id: "vaingloriousplus-022-2",
    template: "hero",
    rank: "plain",
    subject: [
      { part: "worm", x: 50, y: 84, scale: 8, paint: "green-500" },
      { part: "debris", x: 50, y: 88, scale: 1.4 },
    ],
  },
  // Vigor: a horned beast grows leaves as it walks.
  {
    id: "vaingloriousplus-022-3",
    template: "hero",
    rank: "legendary",
    subject: [
      { part: "great-tree", x: 78, y: 84, scale: 0.5, paint: "green-500" },
      { part: "beast", x: 44, y: 86, scale: 2.8, paint: "green-700" },
      { part: "flowers", x: 26, y: 88, scale: 1.3 },
    ],
  },
  // It That Betrays: a pale many-limbed thing reaches for what is yours.
  {
    id: "vaingloriousplus-022-4",
    template: "spell",
    rank: "legendary",
    figure: { x: 50, y: 84, scale: 1.15, pose: "pose-reach", look: { head: "head-void", hair: "antennae", outfit: "outfit-void", item: null, skin: "slate-100", cloth: "violet-700" } },
    subject: [
      { part: "shadow-tendril", x: 26, y: 72, scale: 1.6, paint: "violet-700" },
      { part: "shadow-tendril", x: 76, y: 72, scale: 1.6, flip: -1, paint: "violet-700" },
      { part: "reaching-hand", x: 70, y: 84, scale: 1.2, paint: "slate-100" },
    ],
  },
  // Smoke: a bank of smoke sits over one lane.
  {
    id: "vaingloriousplus-t-smoke",
    template: "field",
    rank: "plain",
    subject: [
      { part: "smoke-billow", x: 50, y: 80, scale: 3.6, paint: "slate-400" },
      { part: "smoke-billow", x: 26, y: 86, scale: 2.6, paint: "slate-700" },
      { part: "smoke-billow", x: 76, y: 86, scale: 2.6, paint: "slate-100" },
      { part: "steam", x: 60, y: 60, scale: 1.2 },
    ],
  },
  // False Vacuum: a bubble of another sky eats the stars.
  {
    id: "vaingloriousplus-t-false-vacuum",
    template: "spell",
    rank: "mythic",
    subject: [
      { part: "void-swirl", x: 50, y: 62, scale: 2, paint: "violet-700" },
      { part: "bubble-column", x: 72, y: 72, scale: 1.1, paint: "cyan-400" },
      { part: "space-rift", x: 50, y: 62, scale: 1.2, paint: "purple-400" },
    ],
  },
];

export function vaingloriousPlusRecipe({ id, template, rank, figure, subject }: VgPlusScene): SceneRecipe {
  const base = vaingloriousRecipe(id, template, rank);
  const scene: SceneRecipe = { ...base, layers: { ...base.layers, subject } };
  return figure === undefined ? scene : { ...scene, figure };
}

export const VAINGLORIOUS_PLUS_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  VAINGLORIOUS_PLUS_SCENES.map((scene) => [scene.id, vaingloriousPlusRecipe(scene)] as const),
);
