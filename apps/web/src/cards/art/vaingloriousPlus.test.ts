// R5865552: the Vainglorious+ set's placeholder art (vaingloriousPlusRecipes.ts), held to what Vainglorious's is
// (vainglorious.test.ts): a scene per catalog entry at its printed rarity, kit parts alone, none turned or gold, every
// picture over its rarity's floor (R3331001), and no other id reaching the recipes (R503).

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { artDataUri } from "./svg.ts";
import { artSpec } from "./procedural.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneRecipeOf, sceneUse, type SceneRecipe } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { compositionOf, themeFor } from "./themes.ts";
import { VAINGLORIOUS_PLUS_PREFIX, VAINGLORIOUS_PLUS_RECIPES, VAINGLORIOUS_PLUS_SCENES } from "./vaingloriousPlusRecipes.ts";
import type { VgRank } from "./vaingloriousRecipes.ts";

const SVG_PREFIX = "data:image/svg+xml,";

/** Every catalog entry of the set, tokens included, in catalog order. */
const SET: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.id.startsWith(VAINGLORIOUS_PLUS_PREFIX));

function rankOf(card: CardDef): VgRank {
  const rarity = card.printedRarity ?? card.rarity;
  return rarity === "Mythic" ? "mythic" : rarity === "Legendary" ? "legendary" : "plain";
}

function pictureOf(card: CardDef, scene: SceneRecipe, radiant: boolean): string {
  return artDataUri(artSpec(card.id, themeFor(card.tags, card.type), compositionOf(card.id, card.type), radiant, null, scene), null, card.id);
}

describe("R5865552 the Vainglorious+ set's placeholder art", () => {
  it("R5865552 the table holds a scene for each entry, in card order, ranked by its printed rarity", () => {
    expect(SET.length).toBeGreaterThan(0);
    expect(VAINGLORIOUS_PLUS_SCENES.map((scene) => [scene.id, scene.rank])).toEqual(SET.map((card) => [card.id, rankOf(card)]));
    for (const card of SET) expect(sceneRecipeOf(card.id), card.id).toBe(VAINGLORIOUS_PLUS_RECIPES[card.id]);
  });

  it("R5865552 every scene draws kit parts in every layer, none turned and none gold, and no two are alike", () => {
    const seen = new Set<string>();
    for (const [id, scene] of Object.entries(VAINGLORIOUS_PLUS_RECIPES)) {
      expect(scene.family, id).toBe("classic");
      for (const layer of SCENE_LAYERS) {
        const placed = scene.layers[layer] ?? [];
        expect(placed.length, `${id} ${layer}`).toBeGreaterThan(0);
        for (const part of placed) {
          expect(Object.hasOwn(SCENE_KIT, part.part), `${part.part} is a part of the kit`).toBe(true);
          expect(part.rotate, part.part).toBeUndefined();
          expect(part.paint ?? "", part.part).not.toMatch(/^gold-/);
        }
      }
      seen.add(JSON.stringify([scene.figure ?? null, scene.layers.subject]));
    }
    expect(seen.size).toBe(SET.length);
  });

  it("R5865552 R3331001 every picture clears its printed rarity's floor, base and Radiant, under the ceiling", () => {
    for (const card of SET) {
      const scene = VAINGLORIOUS_PLUS_RECIPES[card.id];
      if (scene === undefined) throw new Error(`${card.id} has no scene`);
      const floor = ART_DETAIL_MIN[card.printedRarity ?? card.rarity];
      expect(sceneUse(composeScene(scene, card.id)).layers, card.id).toBeGreaterThanOrEqual(floor.layers);
      for (const radiant of [false, true]) {
        const uri = pictureOf(card, scene, radiant);
        expect(artElements(decodeURIComponent(uri.slice(SVG_PREFIX.length))), `${card.id} ${String(radiant)}`).toBeGreaterThanOrEqual(floor.elements);
        expect(uri.length, `${card.id} ${String(radiant)}`).toBeLessThanOrEqual(ART_DETAIL_MAX_BYTES);
      }
    }
  });

  it("R503 no id outside the set reaches the set's recipes", () => {
    const ours = new Set<SceneRecipe>(Object.values(VAINGLORIOUS_PLUS_RECIPES));
    for (const card of Object.values(CATALOG)) {
      if (card.id.startsWith(VAINGLORIOUS_PLUS_PREFIX)) continue;
      const scene = sceneRecipeOf(card.id);
      expect(scene !== null && ours.has(scene), card.id).toBe(false);
    }
  });
});
