// R9249053: the Battlegrounds set's pictures. A card new to the mode draws a recipe of its own (battlegroundsRecipes.ts),
// at or above its rarity's detail floor and under the ceiling; a rewrite draws its original's and has none.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { proceduralCardArtUri } from "../../patches/cardArt.ts";
import { BATTLEGROUNDS_RECIPES, BATTLEGROUNDS_SCENE_CARDS } from "./battlegroundsRecipes.ts";
import { artSubjectOf } from "./fusedArt.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, ART_DETAIL_SHORT, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneRecipeOf, sceneUse } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { recipe, svgOf } from "../../test/artScene.tsx";

const SET: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.set === "Battlegrounds");

const NEW = SET.filter((card) => card.lookOf === undefined);
const REWRITES = SET.filter((card) => card.lookOf !== undefined);

describe("R9249053 the Battlegrounds set's art", () => {
  it("R9249053 a rewrite has no recipe and draws its original's picture", () => {
    expect(REWRITES.length).toBeGreaterThan(0);
    for (const card of REWRITES) {
      const original = CATALOG[card.lookOf ?? ""];
      if (original === undefined) throw new Error(`${card.id} wears no card`);
      expect(sceneRecipeOf(card.id), card.id).toBeNull();
      expect(artSubjectOf({ defId: card.id, name: card.name, tags: card.tags }, (id) => CATALOG[id]), card.id).toEqual({
        defId: original.id,
        name: original.name,
        tags: original.tags,
      });
    }
  });

  it("R9249053 every card new to the mode draws a recipe of its own, from parts of the kit, clearing its rarity's floor", () => {
    expect(BATTLEGROUNDS_SCENE_CARDS.map(([id]) => id)).toEqual(NEW.map((card) => card.id));
    const seen = new Set(NEW.map((card) => JSON.stringify(recipe(card.id))));
    expect(seen.size).toBe(NEW.length);
    for (const card of NEW) {
      const scene = recipe(card.id);
      expect(scene, card.id).toBe(BATTLEGROUNDS_RECIPES[card.id]);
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
