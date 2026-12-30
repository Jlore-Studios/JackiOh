// R3331000: a card's picture composed as a scene (ART.md, "Scene recipes and kits"). A scene recipe
// (sceneRecipes.ts) is data per card: a sky, a light, an emblem and layers from the back of the
// picture to its front (sky, far, mid, subject, near, light, particles), each a list of placements of
// kit parts (sceneKit.ts, figureKit.ts). `composeScene` draws the parts from one stream seeded by the
// card's id (or a picture's own seed, `core-002#alt`), so a placement's copies vary card by card and
// the Radiant face, which only repaints, keeps every shape. `withScene` lays a composed scene into the
// procedural painter's `ArtSpec`, so every painter that hands it a recipe card prints, moves, splits
// (Out of frame) and restyles it as it does any other picture. A card with no recipe never reaches
// here and draws its picture byte for byte. R3396000, R3397000, R3404000, R3398000, R3406000, R3394000, R3388000: a
// Classic+, Meditative+, Training Grounds, Meditative, Core or Classic card offered Alt art, one of Stinkyscape's
// later cards #3406 lists, and one of its cards 1 to 90 or the Dormant Starship #3394 lists (Olivian Expanse and the
// early Starship Pieces among them), draws an alt recipe of its own (sceneRecipes.ts `ALT_SCENE_RECIPES`) under its
// Alt art seed alone. R3391000: a seventh kind of scenery, craft (ships, drones and vehicles), and a placement may
// turn a pointing part (`rotate`); a placement with none draws from its stream exactly as before. Presentation only
// (CLAUDE.md rule 7): the art reads a card's id, never anything hidden.

import { hashId, round2, seededRandom } from "./hash.ts";
import type { DIORAMAS } from "./dioramas/table.ts";
import type { drawFigure, FigureLook, PoseId, FigurePartId } from "./figureKit.ts";
import type { ShowcaseFamily } from "./pictures.ts";
import type { ArtSpec, RidgeRole } from "./procedural.ts";
import type { SCENE_KIT, SceneryPartId } from "./sceneKit.ts";
import type { ALT_SCENE_RECIPES, SCENE_RECIPES } from "./sceneRecipes.ts";
import type { STARSHIP_DESIGNS } from "./starshipHulls.ts";
import type { anomalySvg, shipyardIdleOf, starshipModuleIconSvg, starshipModuleSvg, starshipSvg, stinkyParts, stinkyscapeSvg } from "./stinkyscape.ts";
import type { mindustrialOverlay, paintsUnderOverlay, stinkyscapePlusSvg, terminusShipParts } from "./stinkyscapeplus.ts";
import { mixHex, RADIANT_MIX, RADIANT_PALETTE } from "./themes.ts";
import type { legacySvg, trainingGroundsSvg } from "./traininggrounds.ts";

export type Rng = () => number;

export { SCENE_BOX } from "./kitDraw.ts";

/** A scene's layers, back to front. */
export type SceneLayer = "sky" | "far" | "mid" | "subject" | "near" | "light" | "particles";
export const SCENE_LAYERS: readonly SceneLayer[] = ["sky", "far", "mid", "subject", "near", "light", "particles"];

/** R2715001: the part of the picture each layer is, which a moving picture moves on its own beat. */
export const SCENE_LAYER_ROLES: Readonly<Record<SceneLayer, RidgeRole>> = {
  sky: "back",
  far: "back",
  mid: "back",
  subject: "subject",
  near: "over",
  light: "light",
  particles: "motes",
};

/**
 * R5012000: the art's own palette, the 50 colours palette.css held before #5012, by name without the `--pal-` prefix
 * (the 25 both still hold agree): the only colours a kit paints with.
 */
export const SCENE_PALETTE = {
  black: "#000000",
  white: "#ffffff",
  "grey-500": "#6b7280",
  "stone-500": "#8a8577",
  "wood-950": "#0e0905",
  "wood-900": "#120b07",
  "wood-800": "#2b170c",
  "wood-700": "#5a341b",
  "wood-600": "#713f12",
  "brass-950": "#2b1800",
  "brass-800": "#4a3c1a",
  "brass-600": "#a86a1f",
  "brass-500": "#c9953f",
  "gold-400": "#f0c04a",
  "gold-300": "#ffd24a",
  "gold-200": "#fde68a",
  "yellow-400": "#facc15",
  parchment: "#efe0bf",
  "red-300": "#fca5a5",
  "red-400": "#f87171",
  "red-500": "#ef4444",
  "red-600": "#c0453f",
  "red-900": "#7f1d1d",
  "ember-500": "#ff5a36",
  "orange-400": "#fb923c",
  "lime-200": "#d9f99d",
  "lime-400": "#a3e635",
  "green-200": "#bbf7d0",
  "green-400": "#4ade80",
  "jade-400": "#4ec98a",
  "green-500": "#22c55e",
  "green-700": "#15803d",
  "green-900": "#14532d",
  "cyan-400": "#22d3ee",
  "sky-300": "#7dd3fc",
  "sky-400": "#38bdf8",
  "blue-200": "#bfdbfe",
  "blue-600": "#3d7bd4",
  "blue-700": "#1d4ed8",
  "blue-800": "#2f5d8c",
  "blue-900": "#1e3a8a",
  "slate-100": "#e8eaf2",
  "slate-400": "#9aa1b8",
  "slate-700": "#3f4964",
  "slate-800": "#2b3349",
  "slate-900": "#141a2e",
  "violet-300": "#c4b5fd",
  "violet-500": "#8b5cf6",
  "violet-700": "#6d28d9",
  "purple-400": "#c084fc",
} as const;

export type PaletteName = keyof typeof SCENE_PALETTE;

/** What a kit part is: seven kinds of scenery (craft holds R3391000's ships, drones and vehicles; R3403000's are objects and creatures) and the five of a figure. */
export type KitCategory =
  | "terrain"
  | "architecture"
  | "plants"
  | "creatures"
  | "objects"
  | "weather"
  | "craft"
  | "pose"
  | "head"
  | "hair"
  | "outfit"
  | "item";

/**
 * One filled shape of a part. A line is drawn as a thin band. `inked` shapes take their family's
 * outline (`SCENE_LINES`); a placement's `paint` repaints the `main` ones, a figure's look its `main`
 * (cloth) and `skin` ones.
 */
export type KitShape = {
  readonly d: string;
  readonly paint: PaletteName;
  readonly opacity: number;
  readonly inked?: boolean;
  readonly main?: boolean;
  readonly skin?: boolean;
};

/**
 * Where a part is drawn: its anchor, its scale and which way it faces; a pointing part (a beam, a meteor)
 * also turns by `rotate` degrees clockwise about its anchor (R3391000), which every other part ignores.
 */
export type PartPlace = { readonly x: number; readonly y: number; readonly s: number; readonly flip: 1 | -1; readonly rotate?: number };

export type KitPart = { readonly category: KitCategory; draw(at: PartPlace, rng: Rng): readonly KitShape[] };

/**
 * A part in a layer: `count` copies, the first at x, y and each other offset by up to `spread`, every
 * copy's scale jittered by `SCENE_SCALE_JITTER`; `paint` repaints the part's `main` shapes.
 */
export type ScenePlacement = {
  readonly part: SceneryPartId;
  readonly x: number;
  readonly y: number;
  readonly scale?: number;
  readonly flip?: 1 | -1;
  readonly count?: number;
  readonly spread?: readonly [number, number];
  readonly paint?: PaletteName;
  /** R3390000: its shapes move on the props beat (R2715001), as a painter's glyphs do; never in the subject layer. */
  readonly props?: true;
  /** R3391000: how far a pointing part turns, in degrees clockwise; none leaves it as drawn. */
  readonly rotate?: number;
  /** R3393000: scales every shape's opacity, for a ghost, a copy or a far thing half seen. */
  readonly fade?: number;
};

/**
 * The figure a recipe's subject layer draws in front of its own parts, standing on x, y. R3393000: `fade` scales
 * its shapes' opacity, for a ghost, a copy or a recruit flickering into being.
 */
export type FigureRecipe = {
  readonly x: number;
  readonly y: number;
  readonly scale: number;
  readonly flip?: 1 | -1;
  readonly pose: PoseId;
  readonly look: FigureLook;
  readonly fade?: number;
};

/** R3390000: a further figure (a crowd, a companion, a rival), drawn in front of its layer's own parts, after the main figure in the subject layer. */
export type ExtraFigure = FigureRecipe & { readonly layer: SceneLayer };

export type SceneRecipe = {
  readonly family: ShowcaseFamily;
  /** The sky's gradient, top to bottom. */
  readonly sky: readonly [PaletteName, PaletteName];
  /** The glow behind every layer. */
  readonly light: { readonly x: number; readonly y: number; readonly r: number; readonly paint: PaletteName; readonly opacity: number };
  /** Where the card's emblem stands in the scene; with none, where the painter's composition put it. */
  readonly emblem?: { readonly x: number; readonly y: number; readonly size: number; readonly rotate: number };
  readonly figure?: FigureRecipe;
  /** R3390000: the scene's other figures, each in its own layer. */
  readonly extras?: readonly ExtraFigure[];
  /**
   * The painter's own subject (its spec's `subjectRidges`, drawn by the card's composition: Ceaseless Void's
   * giant, R3338001) stands in the subject layer in front of the layer's parts, in place of a figure.
   */
  readonly ownSubject?: boolean;
  readonly layers: Partial<Record<SceneLayer, readonly ScenePlacement[]>>;
};

/** A composed shape: the layer it lies in and the part it came from. */
export type SceneShape = KitShape & { readonly layer: SceneLayer; readonly part: SceneryPartId | FigurePartId; readonly props?: true };

/** Salts the scene's stream, so it shares no draw with the painter's own. */
export const SCENE_SALT = 0x5ce7e331;
/** What ends a card's id in a picture's own seed (`core-002#alt`, pictures.ts `artSeedOf`). */
export const SCENE_SEED_SEPARATOR = "#";
/** R3396000: the picture whose seed (`<id>#alt`, pictures.ts `artSeedOf`) reads the card's alt recipe. */
export const SCENE_ALT_PICTURE = "alt";
/** How far a Radiant face mixes each layer's paint toward its gold. */
export const SCENE_RADIANT_MIX = 0.5;
/** How much brighter a Radiant face's glow is, as the painter's is. */
export const SCENE_RADIANT_GLOW_BOOST = 0.1;
/** The fewest parts the kits hold, the figure kit's included. */
export const SCENE_KIT_MIN_PARTS = 60;
/** The fewest parts each kind of scenery holds. */
export const SCENE_KIT_MIN_PER_CATEGORY = 6;
/** How far each copy's scale strays from its placement's, either way. */
export const SCENE_SCALE_JITTER = 0.08;

/** Each layer's gold, which a Radiant face mixes its paint toward. */
export const SCENE_RADIANT_GOLD: Readonly<Record<SceneLayer, string>> = {
  sky: RADIANT_PALETTE.sky[0],
  far: RADIANT_PALETTE.ridges[0],
  mid: RADIANT_PALETTE.ridges[1],
  subject: RADIANT_PALETTE.emblem.fill,
  near: RADIANT_PALETTE.ridges[2],
  light: RADIANT_PALETTE.glow,
  particles: RADIANT_PALETTE.mote,
};

/** Each family's outline on its `inked` shapes (ART.md's art bible), or none. */
export const SCENE_LINES: Readonly<Record<ShowcaseFamily, { readonly paint: PaletteName; readonly width: number } | null>> = {
  core: null,
  classic: { paint: "slate-900", width: 0.5 },
  meditative: { paint: "slate-900", width: 0.9 },
  stinkyscape: { paint: "black", width: 0.4 },
  "training-grounds": { paint: "wood-950", width: 0.7 },
};

function between(rng: Rng, low: number, high: number): number {
  return low + (high - low) * rng();
}

/** R3393000: `shape` with its opacity scaled by `fade`, or `shape` itself when there is none. */
function faded<T extends KitShape>(shape: T, fade: number | undefined): T {
  return fade === undefined ? shape : { ...shape, opacity: shape.opacity * fade };
}

/**
 * #9112: the painters of the Stinkyscape, Stinkyscape+ and Training Grounds pictures and of the Starships, which
 * load with the scene tables, since no face is drawn before those are in. What the first load reads of them without
 * drawing is in stinkySubject.ts, yardSubject.ts and starshipParts.ts.
 */
export type ScenePainters = {
  readonly stinkyscapeSvg: typeof stinkyscapeSvg;
  readonly stinkyParts: typeof stinkyParts;
  readonly starshipSvg: typeof starshipSvg;
  readonly starshipModuleIconSvg: typeof starshipModuleIconSvg;
  readonly starshipModuleSvg: typeof starshipModuleSvg;
  readonly anomalySvg: typeof anomalySvg;
  readonly shipyardIdleOf: typeof shipyardIdleOf;
  readonly stinkyscapePlusSvg: typeof stinkyscapePlusSvg;
  readonly mindustrialOverlay: typeof mindustrialOverlay;
  readonly paintsUnderOverlay: typeof paintsUnderOverlay;
  readonly terminusShipParts: typeof terminusShipParts;
  readonly trainingGroundsSvg: typeof trainingGroundsSvg;
  readonly legacySvg: typeof legacySvg;
  readonly STARSHIP_DESIGNS: typeof STARSHIP_DESIGNS;
};

/**
 * The four tables a scene is drawn from, the painters (#9112) and the Mythics' dioramas (#3499). They reach the client in
 * a chunk `loadSceneData()` (`sceneLoader.ts`) fetches beside the engine module, so the first load carries none of them
 * (#4222). `scene.ts` keeps the API, the types and the small constants; the data arrives here through `installSceneData`.
 */
export type SceneTables = ScenePainters & {
  readonly SCENE_KIT: typeof SCENE_KIT;
  readonly SCENE_RECIPES: typeof SCENE_RECIPES;
  readonly ALT_SCENE_RECIPES: typeof ALT_SCENE_RECIPES;
  readonly drawFigure: typeof drawFigure;
  readonly DIORAMAS: typeof DIORAMAS;
};

let installed: SceneTables | null = null;

/** Fill the slot `sceneRecipeOf` and `composeScene` read. Idempotent: the same tables again are fine. */
export function installSceneData(tables: SceneTables): void {
  installed = tables;
}

/** Whether `loadSceneData()` has filled the slot: every face waits for it behind a gate (#4222). */
export function sceneDataReady(): boolean {
  return installed !== null;
}

/** Tests only: empty the slot, back to before `loadSceneData()`. */
export function clearSceneDataForTests(): void {
  installed = null;
}

/** The slot, or a clear error naming the load: a face drawn too early fails instead of drawing the painter's picture (mirrors `wasm/index.ts`'s `call`). */
function tables(name: string): SceneTables {
  if (installed === null) {
    throw new Error(`the scene tables are not loaded: await loadSceneData() before calling ${name}`);
  }
  return installed;
}

/** #9112: the painters, for `caller` to draw with; throws before `loadSceneData()`, as `sceneRecipeOf` does. */
export function scenePainters(caller: string): ScenePainters {
  return tables(caller);
}

/** #3499: every Mythic's diorama (dioramas/table.ts), or null before `loadSceneData()`. */
export function installedDioramas(): SceneTables["DIORAMAS"] | null {
  return installed?.DIORAMAS ?? null;
}

/**
 * The card's recipe, read by its id alone (a picture's own seed keeps the card's), or null. R3396000, R3397000,
 * R3404000, R3398000, R3406000, R3394000, R3388000: a Classic+, Meditative+, Training Grounds, Meditative, Core or
 * Classic card offered Alt art, one of Stinkyscape's later cards #3406 lists, and one of its cards 1 to 90 or the
 * Dormant Starship #3394 lists (Olivian Expanse and the early Starship Pieces among them), draws its alt recipe under
 * its Alt art seed (`<id>#alt`) alone; every other seed of it, a repaint's among them, keeps its recipe (or, for a card
 * with none, its painter's picture).
 */
export function sceneRecipeOf(seedId: string): SceneRecipe | null {
  const { SCENE_RECIPES, ALT_SCENE_RECIPES } = tables("sceneRecipeOf");
  const cut = seedId.indexOf(SCENE_SEED_SEPARATOR);
  const id = cut < 0 ? seedId : seedId.slice(0, cut);
  if (cut >= 0 && seedId.slice(cut + SCENE_SEED_SEPARATOR.length) === SCENE_ALT_PICTURE && Object.hasOwn(ALT_SCENE_RECIPES, id)) return ALT_SCENE_RECIPES[id] ?? null;
  return Object.hasOwn(SCENE_RECIPES, id) ? (SCENE_RECIPES[id] ?? null) : null;
}

/** Every shape of the scene, back to front, drawn from `seedId`'s scene stream; the same on both faces. */
export function composeScene(recipe: SceneRecipe, seedId: string): SceneShape[] {
  const { SCENE_KIT, drawFigure } = tables("composeScene");
  const rng = seededRandom((hashId(seedId) ^ SCENE_SALT) >>> 0);
  const out: SceneShape[] = [];
  for (const layer of SCENE_LAYERS) {
    for (const placed of recipe.layers[layer] ?? []) {
      const kit = SCENE_KIT[placed.part];
      const copies = placed.count ?? 1;
      const [dx, dy] = placed.spread ?? [0, 0];
      for (let copy = 0; copy < copies; copy += 1) {
        const x = copy === 0 ? placed.x : placed.x + between(rng, -dx, dx);
        const y = copy === 0 ? placed.y : placed.y + between(rng, -dy, dy);
        const s = (placed.scale ?? 1) * (1 + between(rng, -SCENE_SCALE_JITTER, SCENE_SCALE_JITTER));
        for (const shape of kit.draw({ x, y, s, flip: placed.flip ?? 1, rotate: placed.rotate }, rng)) {
          const paint = shape.main === true && placed.paint !== undefined ? placed.paint : shape.paint;
          out.push({ ...faded(shape, placed.fade), paint, layer, part: placed.part, ...(placed.props === true ? { props: true as const } : {}) });
        }
      }
    }
    // The figure stands in front of the subject layer's own parts.
    if (layer === "subject" && recipe.figure !== undefined) {
      for (const shape of drawFigure(recipe.figure, rng)) out.push({ ...faded(shape, recipe.figure.fade), layer });
    }
    // R3390000: the scene's other figures stand in front of their layers' parts, after the main figure. R3393000: a fade
    // scales a placement's or a figure's opacity; one with none draws as it did.
    for (const extra of recipe.extras ?? []) if (extra.layer === layer) for (const shape of drawFigure(extra, rng)) out.push({ ...faded(shape, extra.fade), layer });
  }
  return out;
}

/** R5264500: one kit part's shape as a face draws it on its own: its path, its palette colour, its opacity, and whether it is outlined. */
export type DrawnKitShape = { readonly d: string; readonly fill: string; readonly opacity: number; readonly inked: boolean };

/**
 * R5264500: one kit part drawn alone at `place` from `seedId`'s own stream, outside any recipe (the cat ears a granted
 * Felinor tag puts on a card, cards/CatEars.tsx), from the tables `loadSceneData()` installed (#4222): none before it.
 */
export function drawKitPart(part: SceneryPartId, place: PartPlace, seedId: string): readonly DrawnKitShape[] {
  if (installed === null) return [];
  const rng = seededRandom((hashId(seedId) ^ SCENE_SALT) >>> 0);
  return installed.SCENE_KIT[part].draw(place, rng).map((shape) => ({
    d: shape.d,
    fill: SCENE_PALETTE[shape.paint],
    opacity: round2(shape.opacity),
    inked: shape.inked === true,
  }));
}

/** How many layers and how many distinct parts a scene draws (R3331001's measure). */
export function sceneUse(shapes: readonly SceneShape[]): { layers: number; parts: number } {
  return { layers: new Set(shapes.map((shape) => shape.layer)).size, parts: new Set(shapes.map((shape) => shape.part)).size };
}

/**
 * `spec` with its picture replaced by the recipe's scene: its ridges are the scene's shapes, its sky,
 * glow and emblem's place the recipe's, and the painter's accent, motes and motif glyphs gone. Its
 * theme, layout, backdrop, sky scheme, emblem glyph, motif and rays stay, so R503's variety and the
 * Radiant rays read as before. A Radiant face mixes each shape toward its layer's gold. A recipe with
 * `ownSubject` keeps the spec's subject ridges, painted as the painter paints them on that face, in front
 * of its subject layer's parts. R3390000: a placement marked `props` moves on the props beat, in place of
 * the glyphs and accent the scene drops.
 */
export function withScene(spec: ArtSpec, recipe: SceneRecipe, seedId: string, radiant: boolean): ArtSpec {
  const shapes = composeScene(recipe, seedId);
  const line = SCENE_LINES[recipe.family];
  const paint = (name: PaletteName, layer: SceneLayer): string =>
    radiant ? mixHex(SCENE_PALETTE[name], SCENE_RADIANT_GOLD[layer], SCENE_RADIANT_MIX) : SCENE_PALETTE[name];
  const drawn: ArtSpec["ridges"][number][] = shapes.map((shape) => {
    const role = shape.props === true ? "props" : SCENE_LAYER_ROLES[shape.layer];
    const ridge = { d: shape.d, fill: paint(shape.paint, shape.layer), opacity: round2(shape.opacity), role };
    return shape.inked === true && line !== null ? { ...ridge, stroke: SCENE_PALETTE[line.paint], strokeWidth: line.width } : ridge;
  });
  const own = recipe.ownSubject === true ? spec.ridges.slice(spec.subjectRidges[0], spec.subjectRidges[1]) : [];
  // The subject layer ends where the near layer's shapes begin; the painter's own subject stands there.
  const subjectAt = SCENE_LAYERS.indexOf("subject");
  const subjectEnd = shapes.filter((shape) => SCENE_LAYERS.indexOf(shape.layer) <= subjectAt).length;
  const ridges = [...drawn.slice(0, subjectEnd), ...own, ...drawn.slice(subjectEnd)];
  const firstSubject = shapes.findIndex((shape) => shape.layer === "subject");
  const subjectFrom = firstSubject < 0 ? subjectEnd : firstSubject;
  const subjectTo = subjectEnd + own.length;
  const [skyTop, skyBottom] = recipe.sky;
  const { light, emblem } = recipe;
  return {
    ...spec,
    sky: {
      from: radiant ? mixHex(SCENE_PALETTE[skyTop], RADIANT_PALETTE.sky[0], RADIANT_MIX) : SCENE_PALETTE[skyTop],
      to: radiant ? mixHex(SCENE_PALETTE[skyBottom], RADIANT_PALETTE.sky[1], RADIANT_MIX) : SCENE_PALETTE[skyBottom],
      angle: spec.sky.angle,
    },
    glow: {
      cx: light.x,
      cy: light.y,
      r: light.r,
      color: radiant ? RADIANT_PALETTE.glow : SCENE_PALETTE[light.paint],
      opacity: round2(radiant ? Math.min(1, light.opacity + SCENE_RADIANT_GLOW_BOOST) : light.opacity),
    },
    ridges,
    emblem: emblem === undefined ? spec.emblem : { ...spec.emblem, x: emblem.x, y: emblem.y, size: emblem.size, rotate: emblem.rotate },
    accent: null,
    motes: [],
    motifGlyphs: [],
    subjectRidges: subjectFrom === subjectTo ? [0, 0] : [subjectFrom, subjectTo],
  };
}
