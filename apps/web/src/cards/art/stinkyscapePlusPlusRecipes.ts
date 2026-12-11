// #5689: the held Stinkyscape++ set's placeholder art, one scene recipe per entry (its 43 cards and three tokens), drawn
// through the procedural painter as Infinite Assault's (R4577009) and Felinors vs Humans' (R5264000) are (ART.md).
// Only `STINKYSCAPE_PLUS_PLUS_PREFIX` ids are keys, so no shipped picture moves (R503).

import { hashId, round2, seededRandom } from "./hash.ts";
import type { PaletteName, SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";
import type { SceneryPartId } from "./sceneKit.ts";

export const STINKYSCAPE_PLUS_PLUS_PREFIX = "stinkyscapeplusplus-";

export type SppTemplate = "launcher" | "miner" | "hangar" | "wilds" | "spell" | "field";

export type SppRank = "plain" | "legendary" | "mythic";

/** An entry's own subject part, its paint, count and scale against the template's. */
export type SppDetail = {
  readonly prop?: SceneryPartId;
  readonly paint?: PaletteName;
  readonly count?: number;
  readonly size?: number;
};

/** Every entry, tokens included, in card order. */
export const STINKYSCAPE_PLUS_PLUS_SCENE_CARDS: readonly (readonly [string, SppTemplate, SppRank, SppDetail?])[] = [
  ["stinkyscapeplusplus-001", "launcher", "plain", { prop: "ship-module", paint: "slate-400" }], // Starpiece Assembler mk3
  ["stinkyscapeplusplus-002", "launcher", "plain", { prop: "ship-module", paint: "sky-400" }], // Starpiece Assembler mk4
  ["stinkyscapeplusplus-003", "launcher", "legendary", { prop: "ship-module", paint: "cyan-400", count: 2 }], // Starpiece Assembler mk5
  ["stinkyscapeplusplus-004", "launcher", "plain", { prop: "missile", paint: "red-500" }], // Axnit Launcher
  ["stinkyscapeplusplus-005", "launcher", "plain", { prop: "ore-chunk", paint: "sky-400", count: 2 }], // Mineral Launcher
  ["stinkyscapeplusplus-006", "launcher", "legendary", { prop: "buoy", paint: "red-500" }], // Spacemine Launcher
  ["stinkyscapeplusplus-006-1", "launcher", "plain", { prop: "buoy", paint: "red-500", size: 0.7 }], // Tiny Spacemine
  ["stinkyscapeplusplus-007", "spell", "plain", { prop: "melon", paint: "violet-300", size: 1.2 }], // Moonmelon
  ["stinkyscapeplusplus-008", "spell", "legendary", { prop: "holo-table", paint: "cyan-400" }], // Catalyst Conference
  ["stinkyscapeplusplus-009", "spell", "plain", { prop: "hourglass", paint: "slate-400", size: 1.4 }], // Circle Back Next Q
  ["stinkyscapeplusplus-010", "wilds", "plain", { prop: "candle", paint: "red-400", size: 2.2 }], // Wax Rager
  ["stinkyscapeplusplus-011", "wilds", "plain", { prop: "frost-shard", paint: "sky-300", count: 3 }], // Snomflake
  ["stinkyscapeplusplus-012", "spell", "plain", { prop: "eye-drone", paint: "violet-500" }], // Psy Op
  ["stinkyscapeplusplus-013", "miner", "plain", { prop: "crystal", paint: "cyan-400", count: 2 }], // Precision Miner mk4
  ["stinkyscapeplusplus-014", "miner", "legendary", { prop: "crystal", paint: "violet-300", count: 3 }], // Precision Miner mk5
  ["stinkyscapeplusplus-015", "miner", "plain", { prop: "ore-chunk", paint: "stone-500", count: 2 }], // Strip Miner mk4
  ["stinkyscapeplusplus-016", "miner", "legendary", { prop: "ore-chunk", paint: "red-600", count: 3 }], // Strip Miner mk5
  ["stinkyscapeplusplus-017", "miner", "plain", { prop: "ice-block", paint: "sky-300" }], // Ice Miner mk4
  ["stinkyscapeplusplus-018", "miner", "legendary", { prop: "ice-block", paint: "blue-200", count: 2 }], // Ice Miner mk5
  ["stinkyscapeplusplus-019", "field", "plain", { prop: "ice-cube", paint: "sky-300", size: 1.2 }], // Icy Heart
  // R6216006: a flying beast of burden, no bug: bugs are the Swarm's.
  ["stinkyscapeplusplus-020", "wilds", "plain", { prop: "beast", paint: "orange-400", size: 1.3 }], // Zubron
  ["stinkyscapeplusplus-021", "wilds", "plain", { prop: "dragon", paint: "blue-700", size: 1.3 }], // Hydrax
  ["stinkyscapeplusplus-022", "field", "plain", { prop: "satellite-dish", paint: "slate-400" }], // Research Station
  ["stinkyscapeplusplus-023", "spell", "plain", { prop: "probe", count: 3, size: 0.8 }], // Probe Swarm
  ["stinkyscapeplusplus-024", "field", "plain", { prop: "jelly-bean", paint: "red-400", count: 3 }], // Jelly Bean Jar
  ["stinkyscapeplusplus-025", "spell", "plain", { prop: "jelly-bean", paint: "lime-400", size: 1.4 }], // Jelly Bean Crumb
  ["stinkyscapeplusplus-026", "field", "plain", { prop: "alien", paint: "slate-700" }], // Infiltrator
  ["stinkyscapeplusplus-027", "hangar", "plain", { prop: "ship-module", paint: "slate-400" }], // Padding
  ["stinkyscapeplusplus-028", "hangar", "plain", { prop: "ship-module", paint: "slate-400", count: 2 }], // More Padding
  ["stinkyscapeplusplus-029", "hangar", "plain", { prop: "ship-module", paint: "stone-500", count: 3 }], // Even More Padding
  ["stinkyscapeplusplus-030", "hangar", "plain", { prop: "ship-module", paint: "blue-600", count: 4 }], // Evenner More Padding
  ["stinkyscapeplusplus-031", "hangar", "plain", { prop: "ship-module", paint: "blue-800", count: 5 }], // Evennist More Padding
  ["stinkyscapeplusplus-032", "hangar", "plain", { prop: "shield-dome", paint: "violet-300" }], // Reality Stabilizer
  ["stinkyscapeplusplus-033", "hangar", "plain", { prop: "satellite", paint: "cyan-400" }], // Navigation Unit
  ["stinkyscapeplusplus-034", "hangar", "plain", { prop: "blast-door", paint: "slate-700" }], // Anchor
  ["stinkyscapeplusplus-035", "hangar", "plain", { prop: "turret", paint: "red-600", count: 2 }], // Broadside-Ready
  ["stinkyscapeplusplus-036", "hangar", "legendary", { prop: "dropship", paint: "sky-400" }], // Above Sky Hangar
  ["stinkyscapeplusplus-037", "hangar", "legendary", { prop: "holo-blueprint", paint: "violet-300", count: 2 }], // Splicing Matrix
  ["stinkyscapeplusplus-038", "hangar", "plain", { prop: "dice", paint: "red-500", size: 1.4 }], // Chancemaker
  ["stinkyscapeplusplus-039", "spell", "mythic", { prop: "portal", paint: "violet-700", size: 1.6 }], // Coda Aeterna
  ["stinkyscapeplusplus-040", "field", "plain", { prop: "fortress", paint: "stone-500", size: 1.3 }], // Mencion Stronghold
  ["stinkyscapeplusplus-041", "spell", "legendary", { prop: "server-rack", paint: "slate-700", count: 2 }], // Coercive Compute Build Out
  ["stinkyscapeplusplus-042", "spell", "legendary", { prop: "scroll", paint: "red-600", size: 1.6 }], // 5 Year Plan
  ["stinkyscapeplusplus-043", "field", "plain", { prop: "fighter", paint: "red-600", size: 1.3 }], // CN C35 Fighter
  ["stinkyscapeplusplus-t-water", "spell", "plain", { prop: "drops", paint: "sky-300", count: 3 }], // Water
  ["stinkyscapeplusplus-t-heavy-water", "spell", "plain", { prop: "drops", paint: "blue-700", count: 3, size: 1.4 }], // Heavy Water
];

const PLACEHOLDER_SALT = 0x56890001;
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

function placed(v: Vary, detail: SppDetail, fallback: SceneryPartId, x: number, y: number, scale: number): ScenePlacement {
  const base: ScenePlacement = { part: detail.prop ?? fallback, x: v.move(x), y: v.move(y), scale: round2(scale * (detail.size ?? 1)), flip: v.flip() };
  const painted = detail.paint === undefined ? base : { ...base, paint: detail.paint };
  return detail.count === undefined ? painted : { ...painted, count: detail.count, spread: PROP_SPREAD };
}

// Counted parts: `stars` draws 8 to 12 shapes a copy, `motes` 3 to 6, `sparks` 3 to 5, `halo` 3.
const stars = (v: Vary): ScenePlacement => ({ part: "stars", x: v.move(50), y: v.move(20), scale: 1.6, count: 2, spread: [26, 8] });
const halo = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "halo", x: v.move(50), y: v.move(52), scale: 2, paint });
const motes = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "motes", x: v.move(50), y: v.move(42), scale: 1.2, count: 3, spread: [20, 16], paint });
const sparks = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "sparks", x: v.move(50), y: v.move(56), scale: 1.3, count: 2, spread: [16, 12], paint });

type Layers = Readonly<Record<SceneLayer, readonly ScenePlacement[]>>;

type Drawn = Pick<SceneRecipe, "sky" | "light"> & { readonly layers: Layers };

const TEMPLATES: Readonly<Record<SppTemplate, (v: Vary, detail: SppDetail) => Drawn>> = {
  // A gun deck over a planet.
  launcher: (v, d) => ({
    sky: ["black", "blue-900"],
    light: { x: 50, y: 52, r: 36, paint: "cyan-400", opacity: 0.32 },
    layers: {
      sky: [stars(v), { part: "nebula", x: v.move(70), y: v.move(26), scale: 1.2, paint: "violet-700" }],
      far: [
        { part: "planet", x: v.move(72), y: v.move(40), scale: 1.6, paint: "blue-800" },
        { part: "satellite", x: v.move(24), y: v.move(30), scale: 0.6, fade: 0.8 },
      ],
      mid: [
        { part: "gantry", x: v.move(14), y: v.move(80), scale: 1.2 },
        { part: "launch-pad", x: 50, y: v.move(92), scale: 1.4 },
      ],
      subject: [{ part: "turret", x: v.move(44), y: v.move(84), scale: 1.4, flip: v.flip() }, placed(v, d, "missile", 62, 46, 1)],
      near: [
        { part: "cable", x: v.move(24), y: 96, scale: 1.1 },
        { part: "console", x: v.move(88), y: 100, scale: 1, flip: -1 },
      ],
      light: [halo(v, "cyan-400"), { part: "thruster-flame", x: v.move(70), y: v.move(52), scale: 0.8, paint: "sky-300" }],
      particles: [sparks(v, "orange-400"), motes(v, "white")],
    },
  }),
  // A drill in an asteroid field.
  miner: (v, d) => ({
    sky: ["black", "slate-900"],
    light: { x: 50, y: 58, r: 34, paint: "orange-400", opacity: 0.34 },
    layers: {
      sky: [stars(v), { part: "planet", x: v.move(78), y: v.move(22), scale: 0.8, paint: "red-400" }],
      far: [
        { part: "asteroid", x: v.move(22), y: v.move(40), scale: 1.2, count: 3, spread: [10, 8] },
        { part: "comet", x: v.move(68), y: v.move(34), scale: 0.9, paint: "sky-300" },
      ],
      mid: [
        { part: "regolith", x: 50, y: v.move(80), paint: "stone-500" },
        { part: "bowl-crater", x: v.move(72), y: v.move(84), scale: 1 },
      ],
      subject: [{ part: "mining-drill", x: v.move(38), y: v.move(74), scale: 1.2, flip: v.flip() }, placed(v, d, "ore-chunk", 64, 80, 1)],
      near: [
        { part: "pickaxe", x: v.move(12), y: v.move(96), scale: 1, flip: v.flip() },
        { part: "ore-chunk", x: v.move(88), y: 98, scale: 0.8, paint: "stone-500" },
      ],
      light: [halo(v, "orange-400"), { part: "tractor-beam", x: v.move(56), y: v.move(52), scale: 1, paint: "cyan-400" }],
      particles: [{ part: "dust", x: v.move(50), y: 92, scale: 1.3 }, sparks(v, "orange-400"), motes(v, "white")],
    },
  }),
  // A piece in the shipyard, under its lights and before a viewport on the stars.
  hangar: (v, d) => ({
    sky: ["slate-900", "blue-900"],
    light: { x: 50, y: 56, r: 36, paint: "sky-300", opacity: 0.3 },
    layers: {
      sky: [{ part: "ceiling-lights", x: 50, y: v.move(10), scale: 1.2 }],
      far: [
        { part: "viewport", x: v.move(44), y: v.move(38), scale: 1.1 },
        { part: "shipyard-crane", x: v.move(82), y: v.move(74), scale: 1.1, flip: -1 },
      ],
      mid: [{ part: "gantry", x: v.move(14), y: v.move(80), scale: 1.1 }],
      subject: [placed(v, d, "ship-module", 52, 72, 1.4), { part: "robot-arm", x: v.move(22), y: v.move(80), scale: 0.9 }],
      near: [
        { part: "cable", x: v.move(70), y: 96, scale: 1.1 },
        { part: "console", x: v.move(12), y: 100, scale: 1 },
      ],
      light: [halo(v, "sky-300"), { part: "light-ring", x: v.move(52), y: v.move(66), scale: 1, paint: "cyan-400" }],
      particles: [sparks(v, "orange-400"), motes(v, "white")],
    },
  }),
  // A creature on an icy moon.
  wilds: (v, d) => ({
    sky: ["blue-900", "violet-700"],
    light: { x: 50, y: 46, r: 36, paint: "violet-300", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(78), y: v.move(20), scale: 0.8 }],
      far: [
        { part: "planet-limb", x: 50, y: v.move(82), paint: "slate-700" },
        { part: "comet", x: v.move(24), y: v.move(30), scale: 1, paint: "sky-300" },
      ],
      mid: [
        { part: "regolith", x: 50, y: v.move(80), paint: "slate-400" },
        { part: "ice-block", x: v.move(80), y: v.move(80), scale: 1.2, count: 2, spread: [6, 3] },
      ],
      subject: [placed(v, d, "space-wasp", 46, 66, 1.6)],
      near: [
        { part: "ice-shard", x: v.move(14), y: v.move(94), scale: 1.1, count: 2, spread: [6, 2] },
        { part: "asteroid", x: v.move(88), y: 98, scale: 1, count: 2, spread: [5, 3] },
      ],
      light: [halo(v, "violet-300"), { part: "lens-flare", x: v.move(70), y: 16, scale: 0.7, paint: "white" }],
      particles: [motes(v, "white"), sparks(v, "sky-300")],
    },
  }),
  // A wormhole in deep space.
  spell: (v, d) => ({
    sky: ["black", "violet-700"],
    light: { x: 50, y: 48, r: 38, paint: "violet-300", opacity: 0.32 },
    layers: {
      sky: [stars(v), { part: "galaxy", x: v.move(24), y: v.move(26), scale: 0.9 }],
      far: [
        { part: "planet", x: v.move(80), y: v.move(70), scale: 1.2, paint: "blue-700" },
        { part: "satellite", x: v.move(22), y: v.move(62), scale: 0.6, fade: 0.8 },
      ],
      mid: [
        { part: "space-rift", x: v.move(50), y: v.move(44), scale: 0.8, fade: 0.7 },
        { part: "wormhole", x: v.move(50), y: v.move(52), scale: 1.2 },
      ],
      subject: [placed(v, d, "capsule", 50, 56, 1.6), { part: "asteroid", x: v.move(24), y: v.move(76), scale: 1, count: 2, spread: [6, 4] }],
      near: [
        { part: "comet", x: v.move(84), y: v.move(86), scale: 1, paint: "cyan-400" },
        { part: "asteroid", x: v.move(12), y: 96, scale: 1.4 },
      ],
      light: [halo(v, "violet-300"), { part: "warp-flash", x: v.move(50), y: v.move(56), scale: 0.8, paint: "cyan-400" }],
      particles: [sparks(v, "white"), motes(v, "violet-300")],
    },
  }),
  // A colony on a moon.
  field: (v, d) => ({
    sky: ["blue-900", "slate-800"],
    light: { x: 50, y: 50, r: 38, paint: "cyan-400", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "planet", x: v.move(76), y: v.move(22), scale: 1, paint: "violet-500" }],
      far: [
        { part: "colony-dome", x: v.move(24), y: v.move(70), scale: 1.1, fade: 0.85 },
        { part: "satellite", x: v.move(80), y: v.move(30), scale: 0.6 },
      ],
      mid: [
        { part: "regolith", x: 50, y: v.move(80), paint: "slate-400" },
        { part: "launch-pad", x: 50, y: v.move(90), scale: 1.3 },
      ],
      subject: [placed(v, d, "reactor", 50, 74, 1.3), { part: "light-ring", x: v.move(50), y: v.move(88), scale: 1.1, paint: "cyan-400" }],
      near: [
        { part: "console", x: v.move(12), y: 100, scale: 1 },
        { part: "cable", x: v.move(84), y: 96, scale: 1.1, flip: -1 },
      ],
      light: [halo(v, "cyan-400"), { part: "god-rays", x: v.move(50), y: 8, scale: 0.9, paint: "white" }],
      particles: [motes(v, "white"), { part: "dust", x: v.move(50), y: 94, scale: 1.2 }],
    },
  }),
};

/** Over its template, a Legendary adds 20 counted shapes at the least and the Mythic 37, to clear their floors (90, 140). */
function setPiece(layers: Layers, rank: SppRank, accent: PaletteName): Layers {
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
    sky: [...layers.sky, { part: "stars", x: 50, y: 28, scale: 2, count: 2, spread: [26, 12] }],
    light: [...layers.light, { part: "halo", x: 50, y: 50, scale: 2.6, paint: accent }],
    particles: [
      ...layers.particles,
      { part: "motes", x: 50, y: 50, scale: 1, count: 4, spread: [32, 34], paint: accent },
      { part: "sparks", x: 50, y: 46, scale: 1.2, count: 2, spread: [22, 18], paint: "white" },
    ],
  };
}

function emblemOf(id: string): NonNullable<SceneRecipe["emblem"]> {
  return { x: hashId(id) % 2 === 0 ? EMBLEM_LEFT : EMBLEM_RIGHT, y: EMBLEM_TOP, size: EMBLEM_SIZE, rotate: 0 };
}

export function stinkyscapePlusPlusRecipe(id: string, template: SppTemplate, rank: SppRank, detail: SppDetail = {}): SceneRecipe {
  const drawn = TEMPLATES[template](varyFor(id), detail);
  return { family: "stinkyscape", sky: drawn.sky, light: drawn.light, emblem: emblemOf(id), layers: setPiece(drawn.layers, rank, drawn.light.paint) };
}

export const STINKYSCAPE_PLUS_PLUS_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  STINKYSCAPE_PLUS_PLUS_SCENE_CARDS.map(([id, template, rank, detail]) => [id, stinkyscapePlusPlusRecipe(id, template, rank, detail)] as const),
);
