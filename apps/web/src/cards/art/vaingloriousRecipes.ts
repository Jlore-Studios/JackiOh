// R5865552: the held Vainglorious set's placeholder art, one scene recipe per entry, drawn through the procedural painter
// as Infinite Assault's (R4577009), Felinors vs Humans' (R5264000) and Stinkyscape++'s (#5689) are (ART.md). The set is a
// battle arena's item shop and its heroes, drawn in JackiOh's own storybook look (Classic's family, its ink line), never
// another game's: an Item stands on the shop's counter under its chandelier, its kind choosing what it is (`ITEM_DETAILS`),
// a hero holds a lane before two rival towers, a spell bursts over the lanes, a field is the arena seen from its edge and
// a trap is a ward hidden in the brush. `hashId(id)` varies offsets and flips so no two are alike; a Legendary and a
// Mythic draw a set piece over their template (`setPiece`), from counted parts, so each clears its floor (richness.ts).
// No part turns (`rotate`) and no paint is gold, which is Radiant's. Presentation only (CLAUDE.md rule 7): a recipe is
// read by the card's id alone, and only `VAINGLORIOUS_PREFIX` ids are keys, so no shipped picture moves (R503).
//
// The table is the set's entries in card order, its tokens after their card, each row its template, the rank its
// printed rarity asks for and its own subject; an Item's row takes its kind's detail (`ITEM_DETAILS`) unless it names
// its own part. It holds a row for each entry the catalog has landed (vainglorious.test.ts holds the two together).

import { hashId, round2, seededRandom } from "./hash.ts";
import type { PaletteName, SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";
import type { SceneryPartId } from "./sceneKit.ts";

export const VAINGLORIOUS_PREFIX = "vainglorious-";

/** The template an entry's scene is drawn from: an Item's shop counter, a hero's lane, a spell, the arena, a ward in the brush. */
export type VgTemplate = "shop" | "hero" | "spell" | "field" | "trap";

/** The set piece a scene draws over its template: none, a Legendary's or a Mythic's, by the rarity the card prints. */
export type VgRank = "plain" | "legendary" | "mythic";

/** An entry's own subject part, its paint, count and scale against the template's. */
export type VgDetail = {
  readonly prop?: SceneryPartId;
  readonly paint?: PaletteName;
  readonly count?: number;
  readonly size?: number;
};

/** The six Item tags the set prints, each an Item's kind (R5865552). */
export type ItemTag = "Item" | "Defense-Item" | "Power-Item" | "Crystal-Item" | "Utility-Item" | "Consumable-Item";

/**
 * What an Item of each kind is on the counter: a plain Item a chest, a Defense Item a shield, a Power Item a blade, a
 * Crystal Item a cut crystal, a Utility Item a map and a Consumable a flask. The colours are its tag chip's (cards.css).
 */
export const ITEM_DETAILS: Readonly<Record<ItemTag, VgDetail>> = {
  Item: { prop: "chest", paint: "brass-500" },
  "Defense-Item": { prop: "shield", paint: "blue-600" },
  "Power-Item": { prop: "blade", paint: "red-500" },
  "Crystal-Item": { prop: "crystal", paint: "cyan-400", size: 1.2 },
  "Utility-Item": { prop: "map", paint: "parchment" },
  "Consumable-Item": { prop: "flask", paint: "red-400", size: 1.2 },
};

/** Every entry, tokens included, in card order, with its template, rank and subject. */
export const VAINGLORIOUS_SCENE_CARDS: readonly (readonly [string, VgTemplate, VgRank, VgDetail?])[] = [
  ["vainglorious-001", "spell", "plain", { prop: "portal" }], // Cataclysm Black
  ["vainglorious-002", "spell", "plain", { prop: "cog" }], // Evil Engine
  ["vainglorious-003", "hero", "plain", { prop: "notebook" }], // 3-Mans Truther
  ["vainglorious-004-1", "hero", "legendary", { prop: "controller" }], // Top Mobile Loser
  ["vainglorious-005", "shop", "plain", ITEM_DETAILS["Defense-Item"]], // Oakheart
  ["vainglorious-006", "shop", "plain", ITEM_DETAILS["Defense-Item"]], // Reflex Block
  ["vainglorious-007", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "helmet" }], // Metal Jacket
  ["vainglorious-008", "shop", "plain", ITEM_DETAILS["Defense-Item"]], // Aegis
  ["vainglorious-009", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "shield" }], // Slumbering Husk
  ["vainglorious-010", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "heal-fountain" }], // Lifespring
  ["vainglorious-011", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "heal-fountain" }], // Fountain of Renewal
  ["vainglorious-012", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "helmet" }], // Atlas Pauldron
  ["vainglorious-013", "hero", "plain", { prop: "beast" }], // Ishtar
  ["vainglorious-013-1", "hero", "plain", { prop: "blade" }], // Living Blade
  ["vainglorious-014", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "jelly-bean" }], // Teleport Beans
  ["vainglorious-015", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "boot-clamp" }], // Sprint Boots
  ["vainglorious-016", "hero", "plain", { prop: "soldier" }], // Lance
  ["vainglorious-017", "hero", "plain", { prop: "beast" }], // Krul
  ["vainglorious-018", "hero", "legendary", { prop: "soldier" }], // Celeste
  ["vainglorious-018-1", "hero", "legendary", { prop: "sand-glass" }], // Fallen Star
  ["vainglorious-019", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Minion's Foot
  ["vainglorious-020", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "closed-tome" }], // Book of Eulogies
  ["vainglorious-021", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Blazing Salvo
  ["vainglorious-022", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "blade" }], // Sorrow Blade
  ["vainglorious-023", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Bonesaw
  ["vainglorious-024", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Breaking Point
  ["vainglorious-025", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Tornado Trigger
  ["vainglorious-026", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "eye" }], // Tyrant's Monocle
  ["vainglorious-027", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Lucky Strike
  ["vainglorious-028", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "bow" }], // Tension Bow
  ["vainglorious-029", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "mask" }], // Serpent Mask
  ["vainglorious-030", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "open-hand" }], // Thieves Gloves
  ["vainglorious-031", "shop", "plain", { ...ITEM_DETAILS["Consumable-Item"], prop: "lantern" }], // VG Flare
  ["vainglorious-032", "shop", "plain", { ...ITEM_DETAILS["Consumable-Item"], prop: "vial" }], // Halcyon Potion
  ["vainglorious-033", "hero", "plain", { prop: "house-cat" }], // Glaive
  ["vainglorious-034", "hero", "plain", { prop: "beast" }], // Taka
  ["vainglorious-035", "hero", "legendary", { prop: "beast" }], // Grumpjaw
  ["vainglorious-036", "hero", "legendary", { prop: "soldier" }], // Tanyay
  ["vainglorious-037", "hero", "plain", { prop: "soldier" }], // Ardan
  ["vainglorious-038", "hero", "mythic", { prop: "beast" }], // Miho
  ["vainglorious-039", "hero", "plain", { prop: "lantern" }], // Coldlight Joracle
  ["vainglorious-040", "hero", "legendary", { prop: "dragon" }], // Alpha
  ["vainglorious-041", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "ray-gun" }], // Flare Gun
  ["vainglorious-042", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "crown" }], // Storm Crown
  ["vainglorious-043", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "ice-cube" }], // Shiversteel
  ["vainglorious-044", "hero", "legendary", { prop: "beast" }], // Catherine
  ["vainglorious-045", "hero", "plain", { prop: "dragon" }], // Twilight Drake
  ["vainglorious-046", "hero", "plain", { prop: "dragon" }], // Midnight Drake
  ["vainglorious-047", "hero", "plain", { prop: "dragon" }], // Sunrise Drake
  ["vainglorious-048", "hero", "plain", { prop: "dragon" }], // Midday Drake
  ["vainglorious-049", "hero", "plain", { prop: "dragon" }], // Drake Breeder
  ["vainglorious-050", "spell", "plain", { prop: "dragon" }], // Conjure Drakes
  ["vainglorious-051", "hero", "plain", { prop: "dragon" }], // GIGA Drake
  ["vainglorious-052", "hero", "plain", { prop: "house-cat" }], // Koshka
  ["vainglorious-053", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Crystal Bit
  ["vainglorious-054", "hero", "legendary", { prop: "soldier" }], // Viola
  ["vainglorious-054-1", "spell", "legendary", { prop: "bell" }], // Harmony Note
  ["vainglorious-054-2", "spell", "legendary", { prop: "bell" }], // Discord Note
  ["vainglorious-055", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Shatterglass
  ["vainglorious-056", "shop", "plain", { ...ITEM_DETAILS["Consumable-Item"], prop: "flask" }], // Healing Flask
  ["vainglorious-057", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "gem-ball" }], // Eclipse Prism
  ["vainglorious-058", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "gem-ball" }], // Heavy Prism
  ["vainglorious-059", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Frostburn
  ["vainglorious-060", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Broken Myth
  ["vainglorious-061", "hero", "legendary", { prop: "beast" }], // Churnwalker
  ["vainglorious-062", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "wire-coil" }], // Alternating Current
  ["vainglorious-062-1", "spell", "plain", { prop: "wire-coil" }], // Second Jolt
  ["vainglorious-063", "hero", "plain", { prop: "beast" }], // Kestrel
  ["vainglorious-064", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "wire-coil" }], // Void Battery
  ["vainglorious-065", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "cog" }], // Clockwork
  ["vainglorious-066", "hero", "plain", { prop: "soldier" }], // Baron
  ["vainglorious-067", "hero", "plain", { prop: "soldier" }], // Vox
  ["vainglorious-068", "hero", "plain", { prop: "soldier" }], // Angry Alex
  ["vainglorious-069", "hero", "mythic", { prop: "beast" }], // Yates
  ["vainglorious-070", "field", "plain", { prop: "cog" }], // Windmill
  ["vainglorious-071", "hero", "plain", { prop: "soldier" }], // Mr. Wide
  ["vainglorious-072", "hero", "plain", { prop: "soldier" }], // Ringo
  ["vainglorious-073", "hero", "plain", { prop: "soldier" }], // Baptiste
  ["vainglorious-074", "spell", "plain", { prop: "vial" }], // Unstable Potion
  ["vainglorious-075", "spell", "plain", { prop: "vial" }], // Stable Potion
  ["vainglorious-076", "hero", "plain", { prop: "vial" }], // Potion Launcher
  ["vainglorious-077", "spell", "plain", { prop: "vial" }], // Potion of Madness
  ["vainglorious-078", "spell", "plain", { prop: "vial" }], // Otherworldly Potions
  ["vainglorious-078-1", "spell", "plain", { prop: "vial" }], // Blastcrystal Potion
  ["vainglorious-078-2", "spell", "plain", { prop: "vial" }], // Volcanic Potion
  ["vainglorious-078-3", "spell", "plain", { prop: "vial" }], // Greater Healing Potion
  ["vainglorious-079", "hero", "plain", { prop: "telescope" }], // Arch Astrologist
  ["vainglorious-079-1", "hero", "plain", { prop: "telescope" }], // Arch Astrologist Prime
  ["vainglorious-080", "hero", "mythic", { prop: "cog" }], // Yile, Mechanical Anomaly
  ["vainglorious-080-1", "hero", "mythic", { prop: "cog" }], // Yile, Mechanical Anomaly Prime
  ["vainglorious-080-2", "hero", "mythic", { prop: "cog" }], // Yile, Mechanical Anomaly Prime Prime
  ["vainglorious-080-3", "spell", "mythic", { prop: "cog" }], // Mechanic Break v1
  ["vainglorious-080-4", "spell", "mythic", { prop: "cog" }], // Mechanic Break v2
  ["vainglorious-080-5", "spell", "mythic", { prop: "cog" }], // Mechanic Break v3
  ["vainglorious-080-6", "hero", "mythic", { prop: "drone-core" }], // Fusatron-3000
  ["vainglorious-081", "spell", "mythic"], // The Mimicked Otherworld
  ["vainglorious-081-1", "field", "mythic", { prop: "ice-cube" }], // Mimicked Frost Lich
  ["vainglorious-081-2", "hero", "mythic", { prop: "wisp" }], // Mimicked Elemental
  ["vainglorious-081-3", "field", "mythic", { prop: "ghost-figure" }], // Mimicked Shadowreaper
  ["vainglorious-081-4", "field", "mythic", { prop: "ghost-figure" }], // Mimicked The Hollow
  ["vainglorious-081-5", "field", "mythic", { prop: "dagger" }], // Mimicked Bloodreaver
  ["vainglorious-082", "spell", "legendary", { prop: "hologram" }], // DC Glitch
  ["vainglorious-083", "hero", "plain", { prop: "gift" }], // Make-a-Wish Felinor
  ["vainglorious-084", "hero", "plain", { prop: "soldier" }], // SAW
  ["vainglorious-085", "hero", "plain", { prop: "beast" }], // TmackTrogg
  ["vainglorious-086", "hero", "plain", { prop: "beast" }], // TmackTroggasaur
  ["vainglorious-087", "spell", "plain", { prop: "sack" }], // Big Grab Bag
  ["vainglorious-087-1", "spell", "plain", { prop: "hammer" }], // Reforger
  ["vainglorious-088", "spell", "plain", { prop: "sack" }], // Small Grab Bag
  ["vainglorious-089", "field", "plain", { prop: "anvil" }], // Eternal Forge
  ["vainglorious-090", "spell", "plain", { prop: "dagger" }], // Armed and Dangerous
  ["vainglorious-091", "spell", "mythic", { prop: "crown" }], // Coronation
  ["vainglorious-092", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "shield" }], // Capacitor Plate

];

const PLACEHOLDER_SALT = 0x58655520;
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

function placed(v: Vary, detail: VgDetail, fallback: SceneryPartId, x: number, y: number, scale: number): ScenePlacement {
  const base: ScenePlacement = { part: detail.prop ?? fallback, x: v.move(x), y: v.move(y), scale: round2(scale * (detail.size ?? 1)), flip: v.flip() };
  const painted = detail.paint === undefined ? base : { ...base, paint: detail.paint };
  return detail.count === undefined ? painted : { ...painted, count: detail.count, spread: PROP_SPREAD };
}

// Counted parts: `stars` draws 8 to 12 shapes a copy, `motes` 3 to 6, `sparks` 3 to 5, `halo` 3.
const stars = (v: Vary): ScenePlacement => ({ part: "stars", x: v.move(50), y: v.move(18), scale: 1.4, count: 2, spread: [26, 8] });
const halo = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "halo", x: v.move(50), y: v.move(56), scale: 2, paint });
const motes = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "motes", x: v.move(50), y: v.move(44), scale: 1.2, count: 3, spread: [20, 16], paint });
const sparks = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "sparks", x: v.move(50), y: v.move(58), scale: 1.3, count: 2, spread: [16, 12], paint });

type Layers = Readonly<Record<SceneLayer, readonly ScenePlacement[]>>;

type Drawn = Pick<SceneRecipe, "sky" | "light"> & { readonly layers: Layers };

const TEMPLATES: Readonly<Record<VgTemplate, (v: Vary, detail: VgDetail) => Drawn>> = {
  // The item shop: the item on its counter under a chandelier and the shop's bunting, its wares on the shelves behind.
  shop: (v, d) => ({
    sky: ["wood-900", "brass-800"],
    light: { x: 50, y: 60, r: 36, paint: "yellow-400", opacity: 0.32 },
    layers: {
      sky: [
        { part: "chandelier", x: v.move(50), y: 10, scale: 1 },
        { part: "bunting", x: 50, y: 6, scale: 1.2, paint: "red-600" },
      ],
      far: [
        { part: "shelf", x: v.move(20), y: v.move(46), scale: 1.1 },
        { part: "weapon-rack", x: v.move(82), y: v.move(52), scale: 1, flip: -1 },
      ],
      mid: [
        { part: "counter", x: 50, y: v.move(86), scale: 1.3 },
        { part: "coin-stack", x: v.move(28), y: v.move(78), scale: 0.8 },
      ],
      subject: [placed(v, d, "chest", 52, 68, 1.3), { part: "coins", x: v.move(72), y: v.move(78), scale: 0.7 }],
      near: [
        { part: "crate", x: v.move(10), y: 100, scale: 1.2 },
        { part: "sack", x: v.move(90), y: 100, scale: 1.1, flip: -1 },
      ],
      light: [halo(v, "yellow-400"), { part: "light-shaft", x: v.move(70), y: 14, scale: 1, paint: "white" }],
      particles: [motes(v, "yellow-400"), sparks(v, "white")],
    },
  }),
  // A hero on a lane at sunset, a tower of each side behind and the side's banner beside.
  hero: (v, d) => ({
    sky: ["blue-800", "orange-400"],
    light: { x: 50, y: 52, r: 36, paint: "orange-400", opacity: 0.3 },
    layers: {
      sky: [
        { part: "cloud", x: v.move(28), y: v.move(18), scale: 1.2, paint: "slate-100" },
        { part: "sun-disc", x: v.move(78), y: v.move(22), scale: 0.8 },
      ],
      far: [
        { part: "tower", x: v.move(16), y: v.move(56), scale: 1, paint: "blue-700" },
        { part: "tower", x: v.move(84), y: v.move(58), scale: 0.9, flip: -1, paint: "red-600" },
      ],
      mid: [
        { part: "lanes", x: 50, y: v.move(84) },
        { part: "tall-grass", x: v.move(78), y: v.move(86), scale: 1 },
      ],
      subject: [placed(v, d, "soldier", 50, 76, 1.5), { part: "banner", x: v.move(30), y: v.move(80), scale: 0.9, paint: "blue-700" }],
      near: [
        { part: "bush", x: v.move(10), y: 100, scale: 1.2 },
        { part: "crystal", x: v.move(90), y: 98, scale: 1, paint: "cyan-400" },
      ],
      light: [halo(v, "orange-400"), { part: "god-rays", x: v.move(50), y: 8, scale: 0.9, paint: "white" }],
      particles: [motes(v, "white"), { part: "leaves", x: v.move(50), y: v.move(60), scale: 1 }],
    },
  }),
  // An ability's burst over the lanes, a rune ring under it.
  spell: (v, d) => ({
    sky: ["violet-700", "blue-900"],
    light: { x: 50, y: 50, r: 38, paint: "cyan-400", opacity: 0.32 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(78), y: v.move(20), scale: 0.7 }],
      far: [
        { part: "hills", x: 50, y: v.move(70), paint: "green-700" },
        { part: "tower", x: v.move(80), y: v.move(62), scale: 0.8, fade: 0.8, paint: "red-600" },
      ],
      mid: [
        { part: "lanes", x: 50, y: v.move(86) },
        { part: "rune-circle", x: v.move(50), y: v.move(80), scale: 1, paint: "cyan-400" },
      ],
      subject: [placed(v, d, "orb", 50, 54, 1.5), { part: "crystal", x: v.move(26), y: v.move(70), scale: 0.9, paint: "violet-300" }],
      near: [
        { part: "boulder", x: v.move(12), y: 98, scale: 1.1 },
        { part: "tall-grass", x: v.move(88), y: 98, scale: 1.1, flip: -1 },
      ],
      light: [halo(v, "cyan-400"), { part: "light-shaft", x: v.move(50), y: 12, scale: 1, paint: "violet-300" }],
      particles: [sparks(v, "cyan-400"), motes(v, "violet-300")],
    },
  }),
  // The arena from its edge: the two sides' fortresses, the lanes between and the jungle's trees.
  field: (v, d) => ({
    sky: ["green-900", "blue-800"],
    light: { x: 50, y: 56, r: 38, paint: "jade-400", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "cloud", x: v.move(70), y: v.move(22), scale: 1, paint: "slate-400" }],
      far: [
        { part: "fortress", x: v.move(80), y: v.move(56), scale: 0.9, paint: "red-600" },
        { part: "fortress", x: v.move(20), y: v.move(60), scale: 0.9, flip: -1, paint: "blue-700" },
      ],
      mid: [
        { part: "lanes", x: 50, y: v.move(82) },
        { part: "tree", x: v.move(36), y: v.move(76), scale: 0.8, count: 2, spread: [8, 3] },
      ],
      subject: [placed(v, d, "crystal", 50, 72, 1.3), { part: "ring-stone", x: v.move(70), y: v.move(86), scale: 0.8 }],
      near: [
        { part: "bush", x: v.move(10), y: 100, scale: 1.2 },
        { part: "pine", x: v.move(90), y: 98, scale: 1, flip: -1 },
      ],
      light: [halo(v, "jade-400"), { part: "god-rays", x: v.move(50), y: 8, scale: 0.9, paint: "white" }],
      particles: [motes(v, "white"), { part: "leaves", x: v.move(50), y: v.move(64), scale: 1 }],
    },
  }),
  // A ward in the brush at night: its eye in the tall grass, a snare beside it and the far tower half seen.
  trap: (v, d) => ({
    sky: ["slate-900", "green-900"],
    light: { x: 50, y: 66, r: 34, paint: "violet-300", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(80), y: v.move(18), scale: 0.7 }],
      far: [
        { part: "pine", x: v.move(24), y: v.move(56), scale: 0.9, count: 3, spread: [10, 4] },
        { part: "tower", x: v.move(80), y: v.move(58), scale: 0.8, fade: 0.7, paint: "red-600" },
      ],
      mid: [
        { part: "tall-grass", x: v.move(30), y: v.move(84), scale: 1.2, count: 2, spread: [10, 2] },
        { part: "bush", x: v.move(76), y: v.move(84), scale: 1.1 },
      ],
      subject: [placed(v, d, "eye", 50, 70, 1.2), { part: "snare", x: v.move(30), y: v.move(88), scale: 1 }],
      near: [
        { part: "fern", x: v.move(10), y: 100, scale: 1.2 },
        { part: "mossy-boulder", x: v.move(90), y: 98, scale: 1, flip: -1 },
      ],
      light: [halo(v, "violet-300"), { part: "light-cone", x: v.move(50), y: v.move(40), scale: 0.9, paint: "violet-300" }],
      particles: [motes(v, "violet-300"), { part: "spore-motes", x: v.move(50), y: v.move(70), scale: 1 }],
    },
  }),
};

/** Over its template, a Legendary adds 20 counted shapes at the least and a Mythic 57, to clear their floors (90, 140). */
function setPiece(layers: Layers, rank: VgRank, accent: PaletteName): Layers {
  if (rank === "plain") return layers;
  if (rank === "legendary") {
    return {
      ...layers,
      sky: [...layers.sky, { part: "stars", x: 50, y: 30, scale: 1.8 }],
      particles: [...layers.particles, { part: "motes", x: 50, y: 52, scale: 1, count: 4, spread: [30, 30], paint: accent }],
    };
  }
  return {
    ...layers,
    sky: [...layers.sky, { part: "stars", x: 50, y: 28, scale: 2, count: 3, spread: [30, 14] }],
    light: [...layers.light, { part: "halo", x: 50, y: 50, scale: 2.6, paint: accent }],
    particles: [
      ...layers.particles,
      { part: "motes", x: 50, y: 50, scale: 1, count: 6, spread: [34, 36], paint: accent },
      { part: "sparks", x: 50, y: 46, scale: 1.2, count: 3, spread: [24, 20], paint: "white" },
    ],
  };
}

function emblemOf(id: string): NonNullable<SceneRecipe["emblem"]> {
  return { x: hashId(id) % 2 === 0 ? EMBLEM_LEFT : EMBLEM_RIGHT, y: EMBLEM_TOP, size: EMBLEM_SIZE, rotate: 0 };
}

export function vaingloriousRecipe(id: string, template: VgTemplate, rank: VgRank, detail: VgDetail = {}): SceneRecipe {
  const drawn = TEMPLATES[template](varyFor(id), detail);
  return { family: "classic", sky: drawn.sky, light: drawn.light, emblem: emblemOf(id), layers: setPiece(drawn.layers, rank, drawn.light.paint) };
}

export const VAINGLORIOUS_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  VAINGLORIOUS_SCENE_CARDS.map(([id, template, rank, detail]) => [id, vaingloriousRecipe(id, template, rank, detail)] as const),
);
