// #6063: the held Vainglorious Sovereigns set's placeholder art (vaingloriousSovereignsRecipes.ts), drawn as the held
// Infinite Assault's (R4577009), Felinors vs Humans' (R5264000) and Stinkyscape++'s are. Every entry of the set, its two
// tokens included, draws a scene recipe of its own in the classic family through the procedural painter, base and
// Radiant, at or above its rarity's detail floor and under the ceiling (R3331001); each table's rank is its card's
// printed rarity; the Legendaries use every layer and move by a recipe of their own (R3340000); no scene turns a part;
// and no id outside the set reaches the new recipes (R503).

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { proceduralCardArtUri } from "../../patches/cardArt.ts";
import { artMotionOf } from "../fullArt.ts";
import { FULL_ART_MOTION } from "./motion.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, ART_DETAIL_SHORT, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneRecipeOf, sceneUse, type SceneLayer, type SceneRecipe } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import {
  VAINGLORIOUS_SOVEREIGNS_PREFIX,
  VAINGLORIOUS_SOVEREIGNS_RECIPES,
  VAINGLORIOUS_SOVEREIGNS_SCENE_CARDS,
  type VsRank,
} from "./vaingloriousSovereignsRecipes.ts";

const SVG_PREFIX = "data:image/svg+xml,";

/** Every catalog entry of the set, tokens included, in catalog order. */
const SET: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.set === "Vainglorious Sovereigns");

function recipe(id: string): SceneRecipe {
  const found = sceneRecipeOf(id);
  if (found === null) throw new Error(`no recipe for ${id}`);
  return found;
}

function svgOf(uri: string): string {
  return decodeURIComponent(uri.slice(SVG_PREFIX.length));
}

/** The set piece a card's printed rarity asks for (a token's printed one, else its own). */
function rankOf(card: CardDef): VsRank {
  const rarity = card.printedRarity ?? card.rarity;
  return rarity === "Legendary" ? "legendary" : "plain";
}

describe("R3331001 R3340000 the held Vainglorious Sovereigns set's placeholder art (#6063)", () => {
  it("R3331001 the table is the set's every entry, tokens included, each drawn from a recipe of its own in the classic family", () => {
    expect(SET.length).toBe(39);
    expect(SET.filter((card) => card.type === "Artifact")).toHaveLength(22);
    expect(SET.filter((card) => card.token)).toHaveLength(2);
    expect(SET.some((card) => (card.printedRarity ?? card.rarity) === "Mythic")).toBe(false);
    expect(VAINGLORIOUS_SOVEREIGNS_SCENE_CARDS.map(([id]) => id)).toEqual(SET.map((card) => card.id));
    // Each table's rank is the rarity its card prints.
    const ranks = new Map<string, VsRank>(VAINGLORIOUS_SOVEREIGNS_SCENE_CARDS.map((row) => [row[0], row[2]] as const));
    const seen = new Map<string, string>();
    for (const card of SET) {
      expect(ranks.get(card.id), card.id).toBe(rankOf(card));
      const scene = recipe(card.id);
      expect(scene, card.id).toBe(VAINGLORIOUS_SOVEREIGNS_RECIPES[card.id]);
      expect(scene.family, card.id).toBe("classic");
      const key = JSON.stringify(scene);
      expect(seen.get(key), `${card.id} draws ${seen.get(key) ?? ""}'s recipe`).toBeUndefined();
      seen.set(key, card.id);
      for (const layer of SCENE_LAYERS) {
        expect((scene.layers[layer] ?? []).length, `${card.id} ${layer}`).toBeGreaterThan(0);
        for (const placed of scene.layers[layer] ?? []) {
          expect(placed.rotate, `${card.id} ${placed.part}`).toBeUndefined();
          expect(Object.hasOwn(SCENE_KIT, placed.part), `${card.id} ${placed.part} is a part of the kit`).toBe(true);
        }
      }
    }
  });

  it("R3331001 every entry clears its rarity's floor, off ART_DETAIL_SHORT, and every picture stays under the ceiling", () => {
    for (const card of SET) {
      const floor = ART_DETAIL_MIN[card.rarity];
      expect(artElements(svgOf(proceduralCardArtUri(card, false))), card.id).toBeGreaterThanOrEqual(floor.elements);
      expect(sceneUse(composeScene(recipe(card.id), card.id)).layers, card.id).toBeGreaterThanOrEqual(floor.layers);
      expect(ART_DETAIL_SHORT.has(card.id), card.id).toBe(false);
      for (const radiant of [false, true]) {
        expect(proceduralCardArtUri(card, radiant).length, `${card.id} ${radiant ? "radiant" : "base"}`).toBeLessThanOrEqual(ART_DETAIL_MAX_BYTES);
      }
    }
  });

  it("R3340000 the Legendaries use every layer and move by a recipe of their own", () => {
    const rare = SET.filter((card) => rankOf(card) !== "plain").map((card) => card.id);
    expect(rare).toEqual(["vainglorioussovereigns-006-1", "vainglorioussovereigns-008-3", "vainglorioussovereigns-008-4"]);
    const others = new Map(Object.entries(FULL_ART_MOTION).filter(([id]) => !rare.includes(id)).map(([id, motion]) => [JSON.stringify(motion), id]));
    for (const id of rare) {
      const layers = new Set<SceneLayer>(composeScene(recipe(id), id).map((shape) => shape.layer));
      for (const layer of SCENE_LAYERS) expect(layers, `${id} ${layer}`).toContain(layer);
      const motion = FULL_ART_MOTION[id];
      expect(motion, id).toBeDefined();
      expect(artMotionOf(id), id).toBe(motion);
      expect(others.get(JSON.stringify(motion)), `${id} moves as another card does`).toBeUndefined();
    }
  });

  it("R503 no id outside the set reaches the set's recipes", () => {
    const keys = Object.keys(VAINGLORIOUS_SOVEREIGNS_RECIPES);
    expect(keys).toHaveLength(SET.length);
    for (const id of keys) expect(id.startsWith(VAINGLORIOUS_SOVEREIGNS_PREFIX), id).toBe(true);
    const ours = new Set<SceneRecipe>(Object.values(VAINGLORIOUS_SOVEREIGNS_RECIPES));
    for (const card of Object.values(CATALOG)) {
      if (card.id.startsWith(VAINGLORIOUS_SOVEREIGNS_PREFIX)) continue;
      const scene = sceneRecipeOf(card.id);
      expect(scene !== null && ours.has(scene), card.id).toBe(false);
      expect(card.set, card.id).not.toBe("Vainglorious Sovereigns");
    }
  });
});
