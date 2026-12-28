// R5865552: the held Vainglorious set's placeholder art (vaingloriousRecipes.ts), as Infinite Assault's (R4577009),
// Felinors vs Humans' (R5264000) and Stinkyscape++'s (#5689): a row per landed entry at its printed rarity; every
// template draws only kit parts, none turned or gold, and clears its rarities' floor (R3331001); no other id reaches
// the recipes (R503).

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef, CardType, Rarity } from "@jackioh/shared";

import { EXTENDED_ART_PICTURE_PCT } from "../constants.ts";
import { HEAD_R, HEAD_RISE, POSE_ANCHORS } from "./figureKit.ts";
import { artDataUri } from "./svg.ts";
import { artSpec } from "./procedural.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneRecipeOf, sceneUse, type SceneRecipe } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { compositionOf, themeFor } from "./themes.ts";
import {
  ITEM_DETAILS,
  VAINGLORIOUS_HERO_SCENES,
  VAINGLORIOUS_PREFIX,
  VAINGLORIOUS_RECIPES,
  VAINGLORIOUS_SCENE_CARDS,
  vaingloriousRecipe,
  type VgRank,
  type VgTemplate,
} from "./vaingloriousRecipes.ts";

const SVG_PREFIX = "data:image/svg+xml,";
const TEMPLATES: readonly VgTemplate[] = ["shop", "hero", "spell", "field", "trap"];
/** The card type each template draws for, which picks the painter's theme and composition. */
const TYPE_OF: Readonly<Record<VgTemplate, CardType>> = { shop: "Spell", hero: "Unit", spell: "Spell", field: "Field Spell", trap: "Trap" };
/** The rarities each rank stands for: the plain template carries Common to Epic. */
const RARITIES: Readonly<Record<VgRank, readonly Rarity[]>> = { plain: ["Common", "Rare", "Epic"], legendary: ["Legendary"], mythic: ["Mythic"] };

/** Every catalog entry of the set the catalog has landed (its ids' prefix), tokens included, in catalog order. */
const SET: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.id.startsWith(VAINGLORIOUS_PREFIX));

/** #10012: every Heroic card of every set, found by its tag so a later one is held too. */
const HEROIC: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.tags.includes("Heroic"));
const HERO_IDS: readonly string[] = ["038", "044", "069", "096-1", "096-2", "106", "177"].map((n) => `${VAINGLORIOUS_PREFIX}${n}`);
/** Where the name banner starts over an Extended art picture in hand, in picture units (measured on the hand face). */
const HAND_NAME_BANNER_Y = 52;
/** How large a hero stands, so it reads at a card's size in hand and on the field; a low pose is drawn larger. */
const HERO_MIN_SCALE = 1.1;
const HERO_MIN_LOW_SCALE = 1.3;
const LOW_POSES: ReadonlySet<string> = new Set(["pose-kneel", "pose-sit", "pose-crouch", "pose-genuflect", "pose-perch"]);

function recipeOf(id: string): SceneRecipe {
  const scene = sceneRecipeOf(id);
  if (scene === null) throw new Error(`${id} has no scene`);
  return scene;
}

/** A scene's main subject, colours aside: its figure's parts when it has one, else its first subject part. */
function mainSubject(scene: SceneRecipe): readonly (string | null)[] {
  if (scene.figure === undefined) return [scene.layers.subject?.[0]?.part ?? null];
  const { pose, look } = scene.figure;
  return [pose, look.head, look.hair, look.outfit, look.item];
}

function backdropOf(scene: SceneRecipe): string {
  return JSON.stringify([scene.layers.far, scene.layers.mid].map((layer) => (layer ?? []).map((placed) => placed.part)));
}

function rankOf(card: CardDef): VgRank {
  const rarity = card.printedRarity ?? card.rarity;
  return rarity === "Mythic" ? "mythic" : rarity === "Legendary" ? "legendary" : "plain";
}

function svgOf(uri: string): string {
  return decodeURIComponent(uri.slice(SVG_PREFIX.length));
}

function pictureOf(id: string, template: VgTemplate, scene: SceneRecipe, radiant: boolean): string {
  const type = TYPE_OF[template];
  return artDataUri(artSpec(id, themeFor([], type), compositionOf(id, type), radiant, null, scene), null, id);
}

describe("R5865552 the held Vainglorious set's placeholder art", () => {
  it("R5865552 the table holds a row for each entry the catalog has landed, in card order, ranked by its printed rarity", () => {
    expect(VAINGLORIOUS_SCENE_CARDS.map(([id]) => id)).toEqual(SET.map((card) => card.id));
    const ranks = new Map<string, VgRank>(VAINGLORIOUS_SCENE_CARDS.map((row) => [row[0], row[2]] as const));
    for (const card of SET) {
      expect(ranks.get(card.id), card.id).toBe(rankOf(card));
      expect(sceneRecipeOf(card.id), card.id).toBe(VAINGLORIOUS_RECIPES[card.id]);
    }
    expect(Object.keys(VAINGLORIOUS_RECIPES)).toHaveLength(SET.length);
    for (const id of Object.keys(VAINGLORIOUS_RECIPES)) expect(id.startsWith(VAINGLORIOUS_PREFIX), id).toBe(true);
  });

  it("R5865552 every template at every rank draws kit parts in every layer, none turned and none gold, in Classic's family", () => {
    const seen = new Set<string>();
    for (const template of TEMPLATES) {
      for (const rank of ["plain", "legendary", "mythic"] as const) {
        for (const [tag, detail] of [["none", {}], ...Object.entries(ITEM_DETAILS)] as const) {
          const id = `${VAINGLORIOUS_PREFIX}9${String(TEMPLATES.indexOf(template))}${tag.length}`;
          const scene = vaingloriousRecipe(id, template, rank, detail);
          expect(scene.family).toBe("classic");
          for (const layer of SCENE_LAYERS) {
            const placed = scene.layers[layer] ?? [];
            expect(placed.length, `${template} ${rank} ${layer}`).toBeGreaterThan(0);
            for (const part of placed) {
              expect(Object.hasOwn(SCENE_KIT, part.part), `${part.part} is a part of the kit`).toBe(true);
              expect(part.rotate, part.part).toBeUndefined();
              expect(part.paint ?? "", part.part).not.toMatch(/^gold-/);
            }
          }
          seen.add(JSON.stringify(vaingloriousRecipe(`${VAINGLORIOUS_PREFIX}${template}-${rank}-${tag}`, template, rank, detail)));
        }
      }
    }
    // Two ids never draw the same scene.
    expect(seen.size).toBe(TEMPLATES.length * 3 * (Object.keys(ITEM_DETAILS).length + 1));
    // An Item's kind is what stands on the counter.
    expect(vaingloriousRecipe("vainglorious-901", "shop", "plain", ITEM_DETAILS["Defense-Item"]).layers.subject?.[0]?.part).toBe("shield");
    expect(vaingloriousRecipe("vainglorious-901", "shop", "plain", ITEM_DETAILS["Consumable-Item"]).layers.subject?.[0]?.part).toBe("flask");
  });

  it("R5865552 R3331001 every template clears the floor of each rarity its rank stands for, base and Radiant, under the ceiling", () => {
    for (const template of TEMPLATES) {
      for (const rank of ["plain", "legendary", "mythic"] as const) {
        const id = `${VAINGLORIOUS_PREFIX}9${String(TEMPLATES.indexOf(template))}${rank.length}`;
        const scene = vaingloriousRecipe(id, template, rank, template === "shop" ? ITEM_DETAILS["Power-Item"] : {});
        for (const rarity of RARITIES[rank]) {
          const floor = ART_DETAIL_MIN[rarity];
          expect(sceneUse(composeScene(scene, id)).layers, `${template} ${rank}`).toBeGreaterThanOrEqual(floor.layers);
          for (const radiant of [false, true]) {
            const uri = pictureOf(id, template, scene, radiant);
            expect(artElements(svgOf(uri)), `${template} ${rank} ${rarity} ${String(radiant)}`).toBeGreaterThanOrEqual(floor.elements);
            expect(uri.length, `${template} ${rank} ${String(radiant)}`).toBeLessThanOrEqual(ART_DETAIL_MAX_BYTES);
          }
        }
      }
    }
  });

  it("R5865552 no Heroic card's main subject is the beast, and none of the seven heroes' scenes draws one in any layer", () => {
    expect(HEROIC.map((card) => card.id)).toEqual(expect.arrayContaining([...HERO_IDS]));
    for (const card of HEROIC) expect(mainSubject(recipeOf(card.id)), card.id).not.toContain("beast");
    for (const id of HERO_IDS) {
      const parts = SCENE_LAYERS.flatMap((layer) => recipeOf(id).layers[layer] ?? []).map((placed) => placed.part);
      expect(parts, id).not.toContain("beast");
    }
  });

  it("R5865552 no two Heroic cards share a subject, colors aside", () => {
    const subjects = HEROIC.map((card) => JSON.stringify(mainSubject(recipeOf(card.id))));
    expect(new Set(subjects).size).toBe(HEROIC.length);
  });

  it("R5865552 the seven heroes differ in pose, item, outfit and backdrop, and each stands large", () => {
    expect(Object.keys(VAINGLORIOUS_HERO_SCENES)).toEqual(HERO_IDS);
    const figures = HERO_IDS.map((id) => {
      const { figure } = recipeOf(id);
      if (figure === undefined) throw new Error(`${id} draws no figure`);
      expect(figure.scale, id).toBeGreaterThanOrEqual(LOW_POSES.has(figure.pose) ? HERO_MIN_LOW_SCALE : HERO_MIN_SCALE);
      expect(figure.fade, id).toBeUndefined();
      return figure;
    });
    for (const values of [
      figures.map((figure) => figure.pose),
      figures.map((figure) => figure.look.item),
      figures.map((figure) => figure.look.outfit),
      HERO_IDS.map((id) => backdropOf(recipeOf(id))),
    ]) {
      expect(new Set(values).size, values.join()).toBe(HERO_IDS.length);
    }
  });

  it("R5865552 R3331001 each hero's scene clears its printed rarity's floor, base and Radiant, under the ceiling", () => {
    for (const id of HERO_IDS) {
      const card = SET.find((found) => found.id === id);
      if (card === undefined) throw new Error(`${id} is not in the catalog`);
      const floor = ART_DETAIL_MIN[card.printedRarity ?? card.rarity];
      const scene = recipeOf(id);
      for (const layer of SCENE_LAYERS) {
        for (const placed of scene.layers[layer] ?? []) {
          expect(Object.hasOwn(SCENE_KIT, placed.part), `${id} ${placed.part}`).toBe(true);
          expect(placed.rotate, `${id} ${placed.part}`).toBeUndefined();
          expect(placed.paint ?? "", `${id} ${placed.part}`).not.toMatch(/^gold-/);
        }
      }
      expect(sceneUse(composeScene(scene, id)).layers, id).toBeGreaterThanOrEqual(floor.layers);
      for (const radiant of [false, true]) {
        const uri = pictureOf(id, "hero", scene, radiant);
        expect(artElements(svgOf(uri)), `${id} ${String(radiant)}`).toBeGreaterThanOrEqual(floor.elements);
        expect(uri.length, `${id} ${String(radiant)}`).toBeLessThanOrEqual(ART_DETAIL_MAX_BYTES);
      }
    }
  });

  it("R5865552 each Legendary hero's head is in the band Extended art shows in hand, below the cut and above the name banner", () => {
    // Extended art stands a square EXTENDED_ART_PICTURE_PCT of the face's height on its foot, so the picture's top is cut.
    const cut = 100 - 10_000 / EXTENDED_ART_PICTURE_PCT;
    const legendary = HERO_IDS.filter((id) => SET.some((card) => card.id === id && (card.printedRarity ?? card.rarity) === "Legendary"));
    expect(legendary).toHaveLength(3);
    for (const id of legendary) {
      const { figure } = recipeOf(id);
      if (figure === undefined) throw new Error(`${id} draws no figure`);
      const center = figure.y + (POSE_ANCHORS[figure.pose].neck[1] - HEAD_RISE) * figure.scale;
      expect(center - HEAD_R * figure.scale, `${id}'s crown of the head`).toBeGreaterThanOrEqual(cut);
      expect(center + HEAD_R * figure.scale, `${id}'s chin`).toBeLessThanOrEqual(HAND_NAME_BANNER_Y);
    }
  });

  it("R503 no id outside the set reaches the set's recipes", () => {
    const ours = new Set<SceneRecipe>(Object.values(VAINGLORIOUS_RECIPES));
    for (const card of Object.values(CATALOG)) {
      if (card.id.startsWith(VAINGLORIOUS_PREFIX)) continue;
      const scene = sceneRecipeOf(card.id);
      expect(scene !== null && ours.has(scene), card.id).toBe(false);
    }
  });
});
