// R6216006 (#6216): bug art is the Swarm's. In the Stinkyscape sets (Stinkyscape, Stinkyscape+, Stinkyscape++)
// only a card tagged Swarm draws a bug: the painter's swarm family (wasps, hornets, a swarm) and any scene part that
// is an insect. S++ #20 Zubron, a flying beast, drew a space wasp until #6216.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

import { SCENE_LAYERS, sceneRecipeOf } from "./scene.ts";
import { FORMER_SWARM, stinkySubject } from "./stinkyscape.ts";

/** The scene kit's insects. */
const BUG_PARTS: ReadonlySet<string> = new Set(["space-wasp", "honeybee", "bee", "beetle", "scarab", "moth", "grub"]);

const STINKYSCAPE_SETS: ReadonlySet<string> = new Set(["Stinkyscape", "Stinkyscape+", "Stinkyscape++"]);

/** Every catalog entry of the Stinkyscape sets, tokens included. */
const CARDS: readonly CardDef[] = Object.values(CATALOG).filter((card) => STINKYSCAPE_SETS.has(card.set));

/** R7619000: a card tagged Swarm, or one issue #7619 took the tag from. */
const isSwarm = (card: CardDef): boolean => card.tags.includes("Swarm") || FORMER_SWARM.has(card.id);

/** The bug parts a card's scene recipe places, in any layer. */
function bugsIn(card: CardDef): string[] {
  const recipe = sceneRecipeOf(card.id);
  if (recipe === null) return [];
  return SCENE_LAYERS.flatMap((layer) => recipe.layers[layer] ?? [])
    .map((placement) => placement.part)
    .filter((part) => BUG_PARTS.has(part));
}

describe("R6216006 only a Swarm card draws a bug", () => {
  it("R6216006 the painter's swarm family is a Swarm card's alone, whatever a name holds", () => {
    const wrong = CARDS.filter((card) => stinkySubject(card.id, card.name, card.tags, card.type).family === "swarm" && !isSwarm(card));
    expect(wrong.map((card) => card.id)).toEqual([]);
    const swarms = CARDS.filter((card) => isSwarm(card) && stinkySubject(card.id, card.name, card.tags, card.type).family === "swarm");
    expect(swarms.length).toBeGreaterThan(0);
  });

  it("R6216006 no scene of a card without the Swarm tag places an insect, and Zubron's places none", () => {
    const wrong = CARDS.filter((card) => !isSwarm(card) && bugsIn(card).length > 0);
    expect(wrong.map((card) => `${card.id}: ${bugsIn(card).join(", ")}`)).toEqual([]);
    const zubron = CARDS.find((card) => card.id === "stinkyscapeplusplus-020");
    if (zubron === undefined) throw new Error("no Zubron");
    expect(sceneRecipeOf(zubron.id)).not.toBeNull();
    expect(bugsIn(zubron)).toEqual([]);
    // The Propagation's Wasp, a Swarm card, still draws its wasps.
    const wasp = CARDS.find((card) => card.id === "stinkyscape-091");
    if (wasp === undefined) throw new Error("no wasp");
    expect(bugsIn(wasp).length).toBeGreaterThan(0);
  });
});
