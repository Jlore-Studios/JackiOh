// #5689: the held Stinkyscape++ set's placeholder art (stinkyscapePlusPlusRecipes.ts), drawn as the held Infinite
// Assault's (R4577009) and Felinors vs Humans' (R5264000) are. Every entry of the set, its two tokens included, draws a
// scene recipe of its own in Stinkyscape's deep-space family through the procedural painter, base and Radiant, at or
// above its rarity's detail floor and under the ceiling (R3331001); each table's rank is its card's printed rarity; the
// Legendaries and the Mythic use every layer and move by a recipe of their own (R3340000), and the Mythic has its
// diorama (R3350000); no scene turns a part or draws one of Stinkyscape's Mythic parts; and no id outside the set
// reaches the new recipes (R503).

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { proceduralCardArtUri } from "../../patches/cardArt.ts";
import { artMotionOf } from "../fullArt.ts";
import { dioramaOf } from "./dioramas/index.ts";
import { FULL_ART_MOTION } from "./motion.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, ART_DETAIL_SHORT, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneRecipeOf, sceneUse, type SceneLayer, type SceneRecipe } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import {
  STINKYSCAPE_PLUS_PLUS_PREFIX,
  STINKYSCAPE_PLUS_PLUS_RECIPES,
  STINKYSCAPE_PLUS_PLUS_SCENE_CARDS,
  type SppRank,
} from "./stinkyscapePlusPlusRecipes.ts";

const SVG_PREFIX = "data:image/svg+xml,";

/** Stinkyscape's Mythic-only parts (#1883's): the placeholder scenes use none of them. */
const STINKYSCAPE_MYTHIC_PARTS = ["skiff", "ancient-rod", "drone-battleship", "wire-coil", "blade-fighter", "fused-hull"];

/** Every catalog entry of the set, tokens included, in catalog order. */
const SET: readonly CardDef[] = Object.values(CATALOG).filter((card) => card.set === "Stinkyscape++");

function recipe(id: string): SceneRecipe {
  const found = sceneRecipeOf(id);
  if (found === null) throw new Error(`no recipe for ${id}`);
  return found;
}

function svgOf(uri: string): string {
  return decodeURIComponent(uri.slice(SVG_PREFIX.length));
}

/** The set piece a card's printed rarity asks for (a token's printed one, else its own). */
function rankOf(card: CardDef): SppRank {
  const rarity = card.printedRarity ?? card.rarity;
  return rarity === "Mythic" ? "mythic" : rarity === "Legendary" ? "legendary" : "plain";
}

describe("R3331001 R3340000 the held Stinkyscape++ set's placeholder art (#5689)", () => {
  it("R3331001 the table is the set's every entry, tokens included, each drawn from a recipe of its own in Stinkyscape's family", () => {
    expect(SET.length).toBe(45);
    expect(SET.filter((card) => card.token)).toHaveLength(2);
    expect(STINKYSCAPE_PLUS_PLUS_SCENE_CARDS.map(([id]) => id)).toEqual(SET.map((card) => card.id));
    // Each table's rank is the rarity its card prints.
    const ranks = new Map<string, SppRank>(STINKYSCAPE_PLUS_PLUS_SCENE_CARDS.map((row) => [row[0], row[2]] as const));
    const seen = new Map<string, string>();
    for (const card of SET) {
      expect(ranks.get(card.id), card.id).toBe(rankOf(card));
      const scene = recipe(card.id);
      expect(scene, card.id).toBe(STINKYSCAPE_PLUS_PLUS_RECIPES[card.id]);
      expect(scene.family, card.id).toBe("stinkyscape");
      const key = JSON.stringify(scene);
      expect(seen.get(key), `${card.id} draws ${seen.get(key) ?? ""}'s recipe`).toBeUndefined();
      seen.set(key, card.id);
      for (const layer of SCENE_LAYERS) {
        expect((scene.layers[layer] ?? []).length, `${card.id} ${layer}`).toBeGreaterThan(0);
        for (const placed of scene.layers[layer] ?? []) {
          expect(placed.rotate, `${card.id} ${placed.part}`).toBeUndefined();
          expect(STINKYSCAPE_MYTHIC_PARTS, `${card.id} ${placed.part}`).not.toContain(placed.part);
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

  it("R3340000 R3350000 the Legendaries and the Mythic use every layer, move by a recipe of their own and the Mythic has its diorama", () => {
    const rare = SET.filter((card) => rankOf(card) !== "plain").map((card) => card.id);
    expect(rare).toHaveLength(11);
    const others = new Map(Object.entries(FULL_ART_MOTION).filter(([id]) => !rare.includes(id)).map(([id, motion]) => [JSON.stringify(motion), id]));
    for (const id of rare) {
      const layers = new Set<SceneLayer>(composeScene(recipe(id), id).map((shape) => shape.layer));
      for (const layer of SCENE_LAYERS) expect(layers, `${id} ${layer}`).toContain(layer);
      const motion = FULL_ART_MOTION[id];
      expect(motion, id).toBeDefined();
      expect(artMotionOf(id), id).toBe(motion);
      expect(others.get(JSON.stringify(motion)), `${id} moves as another card does`).toBeUndefined();
    }
    const mythics = SET.filter((card) => rankOf(card) === "mythic");
    expect(mythics.map((card) => card.id)).toEqual(["stinkyscapeplusplus-039"]);
    for (const card of mythics) expect(dioramaOf(card.id)?.id, card.id).toBe(card.id);
  });

  it("R503 no id outside the set reaches the set's recipes", () => {
    const keys = Object.keys(STINKYSCAPE_PLUS_PLUS_RECIPES);
    expect(keys).toHaveLength(SET.length);
    for (const id of keys) expect(id.startsWith(STINKYSCAPE_PLUS_PLUS_PREFIX), id).toBe(true);
    const ours = new Set<SceneRecipe>(Object.values(STINKYSCAPE_PLUS_PLUS_RECIPES));
    for (const card of Object.values(CATALOG)) {
      if (card.id.startsWith(STINKYSCAPE_PLUS_PLUS_PREFIX)) continue;
      const scene = sceneRecipeOf(card.id);
      expect(scene !== null && ours.has(scene), card.id).toBe(false);
      expect(card.set, card.id).not.toBe("Stinkyscape++");
    }
  });
});
