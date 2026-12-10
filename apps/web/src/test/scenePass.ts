// R3393000, R3393001: the scene pass of Meditative+ and Training Grounds, the one census its two tests read:
// cards/art/setScenes.test.ts holds it to the catalog on every pull request, and
// e2e/cypress/component/set-scenes.cy.tsx, which only the daily super run runs, draws it (#6208).

import { CATALOG } from "@jackioh/cards";
import type { CardDef, Rarity } from "@jackioh/shared";

/** Every Meditative+ and Training Grounds catalog entry, tokens and Legacy cards included, in id order. */
export const SCENE_PASS: readonly CardDef[] = Object.values(CATALOG)
  .filter((card) => card.set === "Meditative+" || card.set === "Training Grounds")
  .sort((a, b) => (a.id < b.id ? -1 : 1));

/** The rarer than Rare, drawn with a foreground, a middle and a background. */
export const SCENE_PASS_DEEP_RARITIES: readonly Rarity[] = ["Epic", "Legendary", "Mythic"];

/** How many entries the pass holds: issue #3393's 94 and #5720's Stasis Field (R5720000). */
export const SCENE_PASS_SIZE = 95;

/** How many of them are Epic or rarer. */
export const SCENE_PASS_DEEP_SIZE = 27;
