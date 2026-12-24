// R8363000: the Puzzle Box set's scenes (puzzleBoxRecipes.ts). Every entry draws a recipe of its own, at or above its
// rarity's detail floor and under the ceiling, and no card outside the set draws one of them.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { proceduralCardArtUri } from "../../patches/cardArt.ts";
import { PUZZLE_BOX_PREFIX, PUZZLE_BOX_RECIPES, PUZZLE_BOX_SCENE_CARDS } from "./puzzleBoxRecipes.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, ART_DETAIL_SHORT, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneRecipeOf, sceneUse, type SceneRecipe } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { recipe, svgOf } from "../../test/artScene.tsx";

const SET: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.set === "Puzzle Box");

describe("R8363000 the Puzzle Box set's art", () => {
  it("R8363000 every entry draws a recipe of its own, from parts of the kit", () => {
    expect(SET.length).toBe(16);
    expect(PUZZLE_BOX_SCENE_CARDS.map(([id]) => id)).toEqual(SET.map((card) => card.id));
    const seen = new Set<string>();
    for (const card of SET) {
      const scene = recipe(card.id);
      expect(scene, card.id).toBe(PUZZLE_BOX_RECIPES[card.id]);
      seen.add(JSON.stringify(scene));
      for (const layer of SCENE_LAYERS) {
        for (const placed of scene.layers[layer] ?? []) expect(Object.hasOwn(SCENE_KIT, placed.part), `${card.id} ${placed.part}`).toBe(true);
      }
    }
    expect(seen.size).toBe(SET.length);
  });

  it("R8363000 every entry clears its rarity's floor and stays under the ceiling", () => {
    for (const card of SET) {
      const floor = ART_DETAIL_MIN[card.rarity];
      expect(artElements(svgOf(proceduralCardArtUri(card, false))), card.id).toBeGreaterThanOrEqual(floor.elements);
      expect(sceneUse(composeScene(recipe(card.id), card.id)).layers, card.id).toBeGreaterThanOrEqual(floor.layers);
      expect(ART_DETAIL_SHORT.has(card.id), card.id).toBe(false);
      for (const radiant of [false, true]) expect(proceduralCardArtUri(card, radiant).length, card.id).toBeLessThanOrEqual(ART_DETAIL_MAX_BYTES);
    }
  });

  it("R8363000 no card outside the set draws one of its recipes", () => {
    const ours = new Set<SceneRecipe>(Object.values(PUZZLE_BOX_RECIPES));
    for (const card of Object.values(CATALOG)) {
      const scene = sceneRecipeOf(card.id);
      expect(scene !== null && ours.has(scene), card.id).toBe(card.id.startsWith(PUZZLE_BOX_PREFIX));
    }
  });
});
