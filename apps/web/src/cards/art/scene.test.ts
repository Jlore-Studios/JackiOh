// R3331000: pictures composed as scenes (scene.ts) from the scene kit (sceneKit.ts) and the figure kit
// (figureKit.ts), by the recipes of sceneRecipes.ts: the kits are whole and clean and keep out of
// Radiant's gold window, the five proof cards draw their scenes on both faces with one geometry and
// clear their floors, and every card with no recipe draws the spec it drew before. The pixels are
// e2e/cypress/component/scene-proofs.cy.tsx's. R3393000: the recipes are the proofs' and every Meditative+
// and Training Grounds entry's (setScenes.test.ts holds those), and none of them paints in the gold window.
// R3352000: and every Classic entry's (classicScenes.test.ts).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef, Rarity } from "@jackioh/shared";

import { proceduralCardArtUri } from "../../patches/cardArt.ts";
import { dioramaOf, slicePieces } from "./dioramas/index.ts";
import { drawFigure, FIGURE_DEFAULT_LOOK, FIGURE_KIT, FIGURE_LOOKS, figureLookFor, POSE_ANCHORS, type FigureLook } from "./figureKit.ts";
import { fmt, seededRandom } from "./hash.ts";
import { motifFor } from "./motifs.ts";
import { artSeedOf } from "./pictures.ts";
import { loadSceneData, resetSceneDataForTests } from "./sceneLoader.ts";
import { artSpec, ART_BOX, type ArtSpec } from "./procedural.ts";
import { ART_DETAIL_MIN, artElements } from "./richness.ts";
import {
  composeScene,
  SCENE_BOX,
  SCENE_KIT_MIN_PARTS,
  SCENE_KIT_MIN_PER_CATEGORY,
  SCENE_LAYERS,
  SCENE_LINES,
  SCENE_PALETTE,
  sceneRecipeOf,
  sceneUse,
  type KitCategory,
  type KitPart,
  type PaletteName,
  type SceneLayer,
  type SceneRecipe,
} from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { ALT_SCENE_RECIPES, SCENE_RECIPES, STINKYSCAPE_91_RECIPES } from "./sceneRecipes.ts";
import { starshipArtOf } from "./starshipParts.ts";
import { STINKYSCAPE_RECIPES } from "./stinkyscapeRecipes.ts";
import {
  anomalyArtUri,
  anomalyMarkup,
  legacyArtUri,
  proceduralArtUri,
  starshipArtUri,
  starshipModuleIconUri,
  starshipModuleUri,
  stinkyscapeArtUri,
  trainingGroundsArtUri,
} from "./svg.ts";
import { compositionFor, compositionOf, themeFor } from "./themes.ts";
import { legacySvg } from "./traininggrounds.ts";
import { inRadiantGold } from "../../test/color.ts";
import { recipe, svgOf } from "../../test/artScene.tsx";
import { def } from "../../test/catalog.ts";

const PROOFS = ["classic-074", "core-002", "core-098", "core-100", "stinkyscape-015"] as const;
const SCENERY: readonly KitCategory[] = ["terrain", "architecture", "plants", "creatures", "objects", "weather", "craft"];
/** The seeds every part is drawn from, enough to reach each branch its stream picks. */
const SEEDS = 40;
/**
 * The two sweeps that draw every part of both kits from each of the SEEDS: heavy by design, 1.6 and 2.0 s on an idle
 * 4-core machine and 5,027 ms on CI's loaded unit shard (#3564), past vitest's default 5 s, and they grow with the kits.
 */
const SWEEP_TIMEOUT_MS = 30_000;
const PATH = /^M[-\d. MLQCAZ]+$/;
/** The rarer than Rare: a scene with a foreground, a middle and a background. */
const DEEP: readonly Rarity[] = ["Epic", "Legendary", "Mythic"];

/** A card's spec as the procedural painter draws it, in its own composition (R3338001), its recipe read from its id. */
function specOf(card: CardDef, radiant: boolean, scene?: SceneRecipe | null): ArtSpec {
  const theme = themeFor(card.tags, card.type);
  const motif = card.id.startsWith("stinkyscape-") ? null : motifFor(card.name, theme);
  const composition = compositionOf(card.id, card.type);
  return scene === undefined ? artSpec(card.id, theme, composition, radiant, motif) : artSpec(card.id, theme, composition, radiant, motif, scene);
}

/** The subject ridges a recipe keeps from the painter's own picture (`ownSubject`), on that face, or none. */
function ownSubjectOf(card: CardDef, radiant: boolean): ArtSpec["ridges"] {
  if (recipe(card.id).ownSubject !== true) return [];
  const old = specOf(card, radiant, null);
  return old.ridges.slice(old.subjectRidges[0], old.subjectRidges[1]);
}

/** Every path a recipe card's face draws, back to front: the scene's, its own subject after the subject layer. */
function sceneDs(card: CardDef, radiant: boolean): string[] {
  const shapes = composeScene(recipe(card.id), card.id);
  const end = shapes.filter((shape) => SCENE_LAYERS.indexOf(shape.layer) <= SCENE_LAYERS.indexOf("subject")).length;
  const ds = shapes.map((shape) => shape.d);
  return [...ds.slice(0, end), ...ownSubjectOf(card, radiant).map((ridge) => ridge.d), ...ds.slice(end)];
}

/** A part's stream for one seed, so each part is drawn at many points of its range. */
function stream(seed: number): () => number {
  return seededRandom(seed);
}

/** Every part of both kits, by id. */
const PARTS: readonly (readonly [string, KitPart])[] = [...Object.entries(SCENE_KIT), ...Object.entries(FIGURE_KIT)];

describe("R3331000 the scene kits", () => {
  it("R3331000 the kit holds SCENE_KIT_MIN_PARTS (60) parts or more, the figure kit's included, each scenery category six or more", () => {
    expect(SCENE_KIT_MIN_PARTS).toBe(60);
    expect(Object.keys(SCENE_KIT).length + Object.keys(FIGURE_KIT).length).toBeGreaterThanOrEqual(SCENE_KIT_MIN_PARTS);
    for (const category of SCENERY) {
      const count = Object.values(SCENE_KIT).filter((part) => part.category === category).length;
      expect(count, category).toBeGreaterThanOrEqual(SCENE_KIT_MIN_PER_CATEGORY);
    }
    // The scenery kit holds scenery only, and the figure kit a figure's parts only, each kind of them.
    for (const part of Object.values(SCENE_KIT)) expect(SCENERY).toContain(part.category);
    const figure = Object.values(FIGURE_KIT).map((part) => part.category);
    for (const category of figure) expect(SCENERY).not.toContain(category);
    for (const category of ["pose", "head", "hair", "outfit", "item"] as const) expect(figure, category).toContain(category);
    expect(Object.keys(SCENE_KIT).filter((id) => Object.hasOwn(FIGURE_KIT, id))).toEqual([]);
  });

  it("R3331000 every part draws clean shapes from any seed", { timeout: SWEEP_TIMEOUT_MS }, () => {
    // Each shape's checks are plain tests, gathered per part into one expect that names every fault by its seed
    // and shape: a vitest expect per check cost ten times the drawing and held this test at its timeout once the
    // kits passed 230 parts (#3396).
    const palette = new Set<string>(Object.keys(SCENE_PALETTE));
    for (const [id, part] of PARTS) {
      const faults: string[] = [];
      for (let seed = 1; seed <= SEEDS; seed += 1) {
        const flip = seed % 2 === 0 ? 1 : -1;
        const shapes = part.draw({ x: 50, y: 60, s: 0.5 + (seed % 5) * 0.25, flip }, stream(seed));
        if (shapes.length < 1 || shapes.length > 12) faults.push(`seed ${seed}: ${shapes.length} shapes`);
        shapes.forEach((shape, k) => {
          if (!PATH.test(shape.d) || /NaN|Infinity|undefined/.test(shape.d)) faults.push(`seed ${seed} #${k}: d ${shape.d}`);
          if (!palette.has(shape.paint)) faults.push(`seed ${seed} #${k}: paint ${shape.paint}`);
          if (!(shape.opacity > 0 && shape.opacity <= 1)) faults.push(`seed ${seed} #${k}: opacity ${shape.opacity}`);
        });
      }
      expect(faults, id).toEqual([]);
    }
  });

  it("R3331000 no base-face scene colour is in Radiant's gold window", { timeout: SWEEP_TIMEOUT_MS }, () => {
    // The window holds SCENE_PALETTE's golds, so the test can fail.
    for (const gold of ["gold-400", "gold-300", "yellow-400"] as const) expect(inRadiantGold(SCENE_PALETTE[gold]), gold).toBe(true);

    const painted = new Set<PaletteName>();
    for (const [, part] of PARTS) {
      for (let seed = 1; seed <= SEEDS; seed += 1) for (const shape of part.draw({ x: 50, y: 60, s: 1, flip: 1 }, stream(seed))) painted.add(shape.paint);
    }
    for (const line of Object.values(SCENE_LINES)) if (line !== null) painted.add(line.paint);
    for (const look of [FIGURE_DEFAULT_LOOK, ...FIGURE_LOOKS.map(([, found]) => found)]) {
      painted.add(look.skin);
      painted.add(look.cloth);
    }
    for (const scene of Object.values(SCENE_RECIPES)) {
      painted.add(scene.sky[0]);
      painted.add(scene.sky[1]);
      painted.add(scene.light.paint);
      for (const layer of SCENE_LAYERS) for (const placed of scene.layers[layer] ?? []) if (placed.paint !== undefined) painted.add(placed.paint);
      if (scene.figure !== undefined) {
        painted.add(scene.figure.look.skin);
        painted.add(scene.figure.look.cloth);
      }
      for (const extra of scene.extras ?? []) {
        painted.add(extra.look.skin);
        painted.add(extra.look.cloth);
      }
    }
    for (const name of painted) expect(inRadiantGold(SCENE_PALETTE[name]), name).toBe(false);
    // And what each recipe card's base face prints: every fill and stroke, its sky and its glow.
    for (const id of Object.keys(SCENE_RECIPES)) {
      const spec = specOf(def(id), false);
      const colors = [spec.sky.from, spec.sky.to, spec.glow.color, ...spec.ridges.flatMap((ridge) => [ridge.fill, ...(ridge.stroke === undefined ? [] : [ridge.stroke])])];
      for (const hex of colors) expect(inRadiantGold(hex), `${id}: ${hex}`).toBe(false);
    }
  });

  it("R5012000 SCENE_PALETTE keeps the art's own 50 colours, and agrees with palette.css on every name both declare", () => {
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../palette.css"), "utf8");
    // Token lines as entries (#4009: the `/^\s*--pal-…$/gm` pattern rescans newline runs).
    const declared = new Map(
      css
        .split("\n")
        .map((line) => /^\s*--pal-([a-z0-9-]+):\s*(#[0-9a-f]{6});$/.exec(line))
        .filter((match) => match !== null)
        .map((match): [string, string] => [match[1] ?? "", match[2] ?? ""]),
    );
    const shared = Object.keys(SCENE_PALETTE).filter((name) => declared.has(name));
    expect(shared).toHaveLength(25);
    for (const name of shared) expect(declared.get(name), name).toBe(SCENE_PALETTE[name as PaletteName]);
    const colours = Object.values(SCENE_PALETTE);
    expect(new Set(colours).size).toBe(50);
    expect(colours).toHaveLength(50);
    for (const hex of colours) expect(hex).toMatch(/^#[0-9a-f]{6}$/);
  });

  it("R3331000 a figure reads as its tag", () => {
    const looks: readonly FigureLook[] = [...FIGURE_LOOKS.map(([, look]) => look), FIGURE_DEFAULT_LOOK];
    const parts = (look: FigureLook): readonly (string | null)[] => [look.head, look.hair, look.outfit, look.item];
    for (const [i, a] of looks.entries()) {
      for (const b of looks.slice(i + 1)) {
        const differ = parts(a).filter((part, k) => part !== parts(b)[k]).length;
        expect(differ, `${JSON.stringify(a)} against ${JSON.stringify(b)}`).toBeGreaterThanOrEqual(2);
      }
    }
    expect(Object.keys(POSE_ANCHORS).length).toBeGreaterThanOrEqual(2);
    // The first tag the card holds wins, and a card with none takes the default.
    expect(figureLookFor(["Felinor"]).head).toBe("head-felinor");
    expect(figureLookFor(["Human", "Jlockeed"]).outfit).toBe("outfit-suit");
    expect(figureLookFor(["Terminus"]).outfit).toBe("outfit-void");
    expect(figureLookFor([])).toBe(FIGURE_DEFAULT_LOOK);
    // A figure draws its pose and every part its look names, each shape tagged with its part.
    for (const look of looks) {
      const shapes = drawFigure({ x: 50, y: 86, scale: 1, pose: "pose-stand", look }, stream(7));
      const drawn = new Set(shapes.map((shape) => shape.part));
      for (const part of ["pose-stand", ...parts(look)]) if (part !== null) expect(drawn, part).toContain(part);
      expect(shapes.some((shape) => shape.paint === look.skin)).toBe(true);
      expect(shapes.some((shape) => shape.paint === look.cloth)).toBe(true);
    }
  });
});

describe("R3331000 the five proof cards", () => {
  it("R3331000 the five proof cards draw their scenes, base and Radiant, with one geometry", () => {
    expect(SCENE_BOX).toBe(ART_BOX);
    // R3392000: the proofs and every Core entry draw from a recipe, and every Classic+ entry (R3390000, which
    // classicPlusScenes.test.ts checks); R3393000: so does every Meditative+ and Training Grounds entry
    // (setScenes.test.ts); R3401000: so does every Meditative entry (meditativeScenes.test.ts); R3403000: so do #3403's
    // Stinkyscape entries (stinkyscape91Scenes.test.ts); R3391000: so do Stinkyscape's cards 1 to 90 of its pass, which
    // hold Arg Arg Defender's (stinkyscapeScenes.test.ts); R3352000: and every Classic entry (classicScenes.test.ts);
    // R4577009: and every Infinite Assault entry (infiniteassault.test.ts); R5264000: and every Felinors vs Humans entry
    // (felinorsvshumans.test.ts); #5689: and every Stinkyscape++ entry (stinkyscapeplusplus.test.ts); R5865552: and
    // every Vainglorious entry (vainglorious.test.ts); R8363000: and every Puzzle Box entry (puzzlebox.test.ts).
    // R9249053: and every Battlegrounds entry new to the mode (battlegrounds.test.ts); §8.20: and every Jlore Jlards
    // entry (jloreJlards.test.ts).
    const core = Object.values(CATALOG).filter((card) => card.set === "Core").map((card) => card.id);
    const passes = Object.values(CATALOG).filter((card) => card.set === "Meditative+" || card.set === "Training Grounds" || card.set === "Classic").map((card) => card.id);
    const checkedElsewhere = (id: string): boolean =>
      id.startsWith("classicplus-") ||
      id.startsWith("meditative-") ||
      id.startsWith("stinkyscapeplus-") ||
      id.startsWith("infiniteassault-") ||
      id.startsWith("felinorsvshumans-") ||
      id.startsWith("stinkyscapeplusplus-") ||
      id.startsWith("vainglorious-") ||
      id.startsWith("vaingloriousplus-") ||
      id.startsWith("puzzlebox-") ||
      id.startsWith("battlegrounds-") ||
      id.startsWith("jlorejlards-");
    expect(Object.keys(SCENE_RECIPES).filter((id) => !checkedElsewhere(id) && !Object.hasOwn(STINKYSCAPE_91_RECIPES, id)).sort()).toEqual(
      [...new Set<string>([...PROOFS, ...core, ...passes, ...Object.keys(STINKYSCAPE_RECIPES)])].sort(),
    );
    for (const id of PROOFS) {
      const card = def(id);
      const shapes = composeScene(recipe(id), id);
      const base = specOf(card, false);
      const radiant = specOf(card, true);
      expect(base.ridges.map((ridge) => ridge.d), id).toEqual(sceneDs(card, false));
      expect(radiant.ridges.map((ridge) => ridge.d), id).toEqual(base.ridges.map((ridge) => ridge.d));
      // A kept subject is the painter's own, painted as the painter paints that face.
      for (const face of [base, radiant]) {
        const own = ownSubjectOf(card, face === radiant);
        for (const ridge of own) expect(face.ridges, id).toContainEqual(ridge);
      }
      base.ridges.forEach((ridge, k) => expect(radiant.ridges[k]?.fill, `${id} #${k}`).not.toBe(ridge.fill));
      expect(radiant.sky, id).not.toEqual(base.sky);
      expect(base.rays, id).toHaveLength(0);
      expect(radiant.rays.length, id).toBeGreaterThan(0);
      // Each face's shapes differ from the picture it drew with no recipe (Classic keeps no fixture of its own).
      for (const face of [false, true]) expect(specOf(card, face).ridges, id).not.toEqual(specOf(card, face, null).ridges);
      // What the face shows draws every shape of the scene, on both faces.
      for (const face of [false, true]) {
        const svg = svgOf(proceduralCardArtUri(card, face));
        for (const shape of shapes) expect(svg.includes(`d="${shape.d}"`), `${id} ${face ? "radiant" : "base"}`).toBe(true);
        for (const ridge of ownSubjectOf(card, face)) expect(svg.includes(`d="${ridge.d}"`), `${id} ${face ? "radiant" : "base"} own`).toBe(true);
      }
    }
  });

  it("R3331000 Ceaseless Void's scene keeps its own composition's giant as its subject, its emblem on the giant's chest", () => {
    // R3338001 drew Ceaseless Void as a hole in the shape of a giant (`CARD_COMPOSITIONS`); its scene stands it
    // in front of the void's swirl in place of a figure. It is the only recipe that keeps its painter's subject.
    expect(PROOFS.filter((id) => recipe(id).ownSubject === true)).toEqual(["core-100"]);
    const card = def("core-100");
    const scene = recipe(card.id);
    expect(scene.figure).toBeUndefined();
    expect(scene.emblem).toBeUndefined();
    for (const radiant of [false, true]) {
      const spec = specOf(card, radiant);
      const old = specOf(card, radiant, null);
      expect(spec.composition).toBe("void");
      expect(ownSubjectOf(card, radiant).length).toBeGreaterThan(0);
      expect(spec.emblem).toEqual(old.emblem);
      const [from, to] = spec.subjectRidges;
      expect(spec.ridges.slice(to - ownSubjectOf(card, radiant).length, to)).toEqual(ownSubjectOf(card, radiant));
      expect(spec.ridges.slice(from, to).every((ridge) => ridge.role === "subject")).toBe(true);
    }
  });

  it("R3331000 each proof card clears its rarity's floor; an Epic or rarer uses far, mid and near", () => {
    for (const id of PROOFS) {
      const card = def(id);
      const floor = ART_DETAIL_MIN[card.rarity];
      const shapes = composeScene(recipe(id), id);
      expect(artElements(svgOf(proceduralCardArtUri(card, false))), id).toBeGreaterThanOrEqual(floor.elements);
      expect(sceneUse(shapes).layers, id).toBeGreaterThanOrEqual(floor.layers);
      const layers = new Set<SceneLayer>(shapes.map((shape) => shape.layer));
      if (DEEP.includes(card.rarity)) for (const layer of ["far", "mid", "near"] as const) expect(layers, `${id} ${layer}`).toContain(layer);
      expect(layers, id).toContain("subject");
    }
    // The proofs span the ladder: Common, Epic and Mythic.
    expect(new Set(PROOFS.map((id) => def(id).rarity))).toEqual(new Set(["Common", "Epic", "Mythic"]));
  });

  it("R3331000 Alt art and a repaint grow the same parts from their own seed", () => {
    for (const id of PROOFS) {
      const scene = recipe(id);
      const normal = composeScene(scene, id);
      for (const picture of ["alt", "night"] as const) {
        const seed = artSeedOf(id, picture);
        expect(seed, id).not.toBe(id);
        // R3398000: Heroic Power and Ceaseless Void, offered Alt art, draw an alt recipe of their own under its seed (coreAltScenes.test.tsx); R3388000: and Corpse Plantation (classicAltScenes.test.tsx).
        if (picture === "alt" && Object.hasOwn(ALT_SCENE_RECIPES, id)) {
          expect(sceneRecipeOf(seed), id).toBe(ALT_SCENE_RECIPES[id]);
          continue;
        }
        expect(sceneRecipeOf(seed), id).toBe(scene);
        const own = composeScene(scene, seed);
        expect(new Set(own.map((shape) => shape.part)), `${id} ${picture}`).toEqual(new Set(normal.map((shape) => shape.part)));
        expect(sceneUse(own), `${id} ${picture}`).toEqual(sceneUse(normal));
        expect(own.map((shape) => shape.d), `${id} ${picture}`).not.toEqual(normal.map((shape) => shape.d));
      }
    }
    // The painter draws that seed's scene.
    const card = def("core-002");
    const theme = themeFor(card.tags, card.type);
    const alt = svgOf(proceduralArtUri(artSeedOf(card.id, "alt"), theme, compositionFor(card.type), false, motifFor(card.name, theme)));
    for (const shape of composeScene(recipe(card.id), artSeedOf(card.id, "alt"))) expect(alt).toContain(`d="${shape.d}"`);
  });

  it("R3331000 a card with no recipe draws the spec it drew without one", () => {
    let checked = 0;
    for (const card of Object.values(CATALOG)) {
      if (sceneRecipeOf(card.id) !== null) continue;
      for (const radiant of [false, true]) expect(specOf(card, radiant), card.id).toEqual(specOf(card, radiant, null));
      checked += 1;
    }
    expect(checked).toBe(Object.keys(CATALOG).length - Object.keys(SCENE_RECIPES).length);
    // Only a recipe card's id, or a picture's own seed of one, finds a recipe.
    for (const id of ["t-12", "", "core-0021", "core-002-1", "#core-002", "classic-074x"]) expect(sceneRecipeOf(id), id).toBeNull();
    expect(sceneRecipeOf("core-002#tarot")).toBe(recipe("core-002"));
  });

  it("R3331000 R3393001 a Legacy card never draws its Core card's scene", () => {
    // R3393001: Legacy: Speciesist draws a scene of its own; its Core card's scene is Speciesist's, never on its face.
    const legacy = def("traininggrounds-041");
    const core = def("core-002");
    const own = composeScene(recipe(legacy.id), legacy.id);
    expect(own.length).toBeGreaterThan(0);
    for (const radiant of [false, true]) {
      const svg = svgOf(legacyArtUri(legacy.id, core.id, core.name, legacy.tags, legacy.type, radiant));
      for (const shape of own) expect(svg).toContain(`d="${shape.d}"`);
      for (const shape of composeScene(recipe(core.id), core.id)) expect(svg).not.toContain(`d="${shape.d}"`);
    }
    // The old picture, its Core card's frozen subject in the yard, is the fallback for a Legacy card with no recipe.
    const theme = themeFor(core.tags, core.type);
    for (const radiant of [false, true]) {
      const svg = legacySvg(legacy.id, core.id, core.name, core.tags, core.type, radiant);
      const old = artSpec(core.id, theme, compositionFor(core.type), radiant, motifFor(core.name, theme), null);
      const [from, to] = old.subjectRidges;
      expect(to).toBeGreaterThan(from);
      for (const ridge of old.ridges.slice(from, to)) expect(svg).toContain(`d="${ridge.d}"`);
      for (const shape of composeScene(recipe(core.id), core.id)) expect(svg).not.toContain(`d="${shape.d}"`);
    }
  });

  it("R3331000 Out of frame's subject is the subject layer and the emblem", () => {
    for (const id of PROOFS) {
      const card = def(id);
      const theme = themeFor(card.tags, card.type);
      const shapes = composeScene(recipe(id), id);
      const part = (which: "backdrop" | "subject"): string =>
        svgOf(
          id.startsWith("stinkyscape-")
            ? stinkyscapeArtUri(id, card.name, card.tags, card.type, false, null, id, null, which)
            : proceduralArtUri(id, theme, compositionOf(card.id, card.type), false, motifFor(card.name, theme), null, null, which),
        );
      const subject = part("subject");
      const backdrop = part("backdrop");
      for (const shape of shapes) {
        expect(subject.includes(`d="${shape.d}"`), `${id} ${shape.part}`).toBe(shape.layer === "subject");
        expect(backdrop.includes(`d="${shape.d}"`), `${id} ${shape.part}`).toBe(shape.layer !== "subject");
      }
      const own = ownSubjectOf(card, false).map((ridge) => ridge.d);
      for (const d of own) {
        expect(subject, `${id} own`).toContain(`d="${d}"`);
        expect(backdrop, `${id} own`).not.toContain(`d="${d}"`);
      }
      const spec = specOf(card, false);
      const [from, to] = spec.subjectRidges;
      expect(spec.ridges.slice(from, to).map((ridge) => ridge.d), id).toEqual([...shapes.filter((shape) => shape.layer === "subject").map((shape) => shape.d), ...own]);
      // The emblem rides with the subject, the sky with the backdrop.
      const emblem = `translate(${fmt(spec.emblem.x)} ${fmt(spec.emblem.y)})`;
      expect(subject, id).toContain(emblem);
      expect(backdrop, id).not.toContain(emblem);
      expect(subject, id).not.toContain('fill="url(#s)"');
    }
  });

  it("R3331000 every painter hands a recipe card to the scene, and a Stinkyscape proof's inked shapes are outlined", () => {
    const card = def("core-002");
    const shapes = composeScene(recipe(card.id), card.id);
    const yard = svgOf(trainingGroundsArtUri(card.id, card.name, card.tags, card.type, false));
    const stinky = svgOf(stinkyscapeArtUri(card.id, card.name, card.tags, card.type, false));
    for (const shape of shapes) {
      expect(yard).toContain(`d="${shape.d}"`);
      expect(stinky).toContain(`d="${shape.d}"`);
    }
    // Core's family draws no line; Stinkyscape's outlines in fine black, Classic's in slate ink.
    expect(svgOf(proceduralCardArtUri(card, false))).not.toContain('fill-rule="evenodd" stroke=');
    for (const [id, family] of [["stinkyscape-015", "stinkyscape"], ["classic-074", "classic"]] as const) {
      const line = SCENE_LINES[family];
      expect(line, family).not.toBeNull();
      if (line === null) continue;
      const inked = composeScene(recipe(id), id).filter((shape) => shape.inked === true);
      expect(inked.length, id).toBeGreaterThan(0);
      const svg = svgOf(proceduralCardArtUri(def(id), false));
      for (const shape of inked) expect(svg, id).toContain(`d="${shape.d}" fill="${SCENE_PALETTE[shape.paint]}" opacity="${fmt(shape.opacity)}" fill-rule="evenodd" stroke="${SCENE_PALETTE[line.paint]}" stroke-width="${line.width}"`);
    }
  });
});

describe("#4222 the scene tables load beside the engine module", () => {
  afterEach(async () => {
    await loadSceneData();
  });

  it("#4222 sceneRecipeOf throws before the tables are installed", async () => {
    resetSceneDataForTests();
    // `core-002` has a recipe, so null would be the wrong picture: the throw fails a face drawn too
    // early instead of caching the painter's picture in `svg.ts`'s `proceduralCache`.
    expect(() => sceneRecipeOf("core-002")).toThrow("the scene tables are not loaded");
    await loadSceneData();
    expect(sceneRecipeOf("core-002")).not.toBeNull();
  });

  it("#9112 a Starship, module icon or anomaly picture asked for before the scene tables throws, and draws once they are in", async () => {
    // These ask for no scene first, so the painters' slot is what stops them. No other test here draws them:
    // `svg.ts` would answer from its cache.
    const ship = starshipArtOf([{ defId: "stinkyscape-058", radiant: false }], true, "The Ninth Life", false);
    const pictures: readonly (readonly [string, () => string])[] = [
      ["starshipArtUri", () => starshipArtUri(ship)],
      ["starshipModuleIconUri", () => starshipModuleIconUri("stinkyscape-058", false)],
      ["starshipModuleUri", () => starshipModuleUri("stinkyscape-058", false)],
      ["anomalyArtUri", () => anomalyArtUri("WH", false)],
      ["anomalyMarkup", () => anomalyMarkup("WH", false)],
    ];
    resetSceneDataForTests();
    for (const [name, draw] of pictures) expect(draw, name).toThrow(`the scene tables are not loaded: await loadSceneData() before calling ${name}`);
    await loadSceneData();
    for (const [name, draw] of pictures) expect(decodeURIComponent(draw()), name).toContain("<svg ");
  });

  it("#3499 a Mythic has no diorama before the scene tables, which hold them, and its own once they are in", async () => {
    resetSceneDataForTests();
    expect(dioramaOf("core-100")).toBeNull();
    // Its picture's painter stops a slice drawn too early, so none is cached as missing.
    expect(() => slicePieces("core-100", false)).toThrow("the scene tables are not loaded");
    await loadSceneData();
    expect(dioramaOf("core-100")?.id).toBe("core-100");
    expect(slicePieces("core-100", false)?.length).toBe(dioramaOf("core-100")?.slices.length);
  });

  it("#4265 #5437 the component specs' support file installs the scene tables beside the module, before a spec loads", () => {
    // The component specs run only in the daily super run, so their setup is held here per pull request.
    const here = dirname(fileURLToPath(import.meta.url));
    const support = readFileSync(join(here, "../../../../../e2e/support/component.tsx"), "utf8");
    const tables = readFileSync(join(here, "../../test/lazyTables.ts"), "utf8");
    const installer = readFileSync(join(here, "../../test/tables/scene.ts"), "utf8");
    expect(support).toContain("installLazyTablesForTests()");
    expect(support).toContain("loadWasm()");
    // #9033: the tables are handed to `installSceneData` by the scene installer, which `lazyTables.ts` calls.
    expect(tables).toContain("installScene(installSceneData);");
    expect(installer).toContain("installScene(SCENE_TABLES);");
  });
});
