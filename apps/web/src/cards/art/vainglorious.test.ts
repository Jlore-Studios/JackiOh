// R5865552: the held Vainglorious set's placeholder art (vaingloriousRecipes.ts), drawn as the held Infinite Assault's
// (R4577009), Felinors vs Humans' (R5264000) and Stinkyscape++'s (#5689) are. The table holds a row for each entry of
// the set the catalog has landed, its rank the rarity the card prints; every template at every rank draws only kit
// parts, in every layer, none turned and none gold, in Classic's family, and clears the detail floor of the rarities it
// stands for (R3331001) under the ceiling; no id outside the set reaches the recipes (R503).

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef, CardType, Rarity } from "@jackioh/shared";

import { artDataUri } from "./svg.ts";
import { artSpec } from "./procedural.ts";
import { ART_DETAIL_MAX_BYTES, ART_DETAIL_MIN, artElements } from "./richness.ts";
import { composeScene, SCENE_LAYERS, sceneRecipeOf, sceneUse, type SceneRecipe } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { compositionOf, themeFor } from "./themes.ts";
import {
  ITEM_DETAILS,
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

  it("R503 no id outside the set reaches the set's recipes", () => {
    const ours = new Set<SceneRecipe>(Object.values(VAINGLORIOUS_RECIPES));
    for (const card of Object.values(CATALOG)) {
      if (card.id.startsWith(VAINGLORIOUS_PREFIX)) continue;
      const scene = sceneRecipeOf(card.id);
      expect(scene !== null && ours.has(scene), card.id).toBe(false);
    }
  });
});
