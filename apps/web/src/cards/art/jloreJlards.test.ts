// §8.20: the Jlore Jlards set's pictures. Every card draws a recipe of its own (jloreJlardsRecipes.ts), at or above
// its rarity's detail floor and under the ceiling.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { proceduralCardArtUri } from "../../patches/cardArt.ts";
import { JLORE_JLARDS_RECIPES, JLORE_JLARDS_SCENE_CARDS } from "./jloreJlardsRecipes.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, ART_DETAIL_SHORT, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneUse } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { recipe, svgOf } from "../../test/artScene.tsx";

const SET: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.set === "Jlore Jlards");

describe("§8.20 the Jlore Jlards set's art", () => {
  it("§8.20 every card draws a recipe of its own, from parts of the kit, clearing its rarity's floor", () => {
    expect(JLORE_JLARDS_SCENE_CARDS.map(([id]) => id)).toEqual(SET.map((card) => card.id));
    expect(new Set(SET.map((card) => JSON.stringify(recipe(card.id)))).size).toBe(SET.length);
    for (const card of SET) {
      const scene = recipe(card.id);
      expect(scene, card.id).toBe(JLORE_JLARDS_RECIPES[card.id]);
      for (const layer of SCENE_LAYERS) {
        for (const placed of scene.layers[layer] ?? []) expect(Object.hasOwn(SCENE_KIT, placed.part), `${card.id} ${placed.part}`).toBe(true);
      }
      const floor = ART_DETAIL_MIN[card.rarity];
      expect(artElements(svgOf(proceduralCardArtUri(card, false))), card.id).toBeGreaterThanOrEqual(floor.elements);
      expect(sceneUse(composeScene(scene, card.id)).layers, card.id).toBeGreaterThanOrEqual(floor.layers);
      expect(ART_DETAIL_SHORT.has(card.id), card.id).toBe(false);
      for (const radiant of [false, true]) expect(proceduralCardArtUri(card, radiant).length, card.id).toBeLessThanOrEqual(ART_DETAIL_MAX_BYTES);
    }
  });
});
