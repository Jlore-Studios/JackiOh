// R2803000: the audit's coverage test over every fx/cards table (https://github.com/Jlore-Studios/JackiOh/blob/cefa23e20e843ca685cb4bf4b9cce979b3aa0046/docs/polish/9-card-animations.md,
// "The tables"): at least FX_COVERAGE_FLOOR of the catalog's non-token cards wears an entry other
// than `none`; every Spell, Field Spell, Trap and Field Trap has a `cast` (or a recipe or set piece
// of its own, or the one `none` a Starship part may wear; R3332000: a Field Spell's own `entrance`, which
// draws its play's landing); every Field Spell wears an `aura`; and every frame sits on a card that may
// carry it, every `entrance` a Unit's or a Field Spell's and every `takeover` a Mythic's. R3400000,
// R3389000: a `{ bespoke }` may wear the aura beside its recipe (`entryAura`), as Classic's Field Spells' signatures do.

import { describe, expect, it } from "vitest";

import { entryOf } from "../../test/setPass.ts";
import { CATALOG } from "../../wire/cards.ts";
import { entryAura, FX_CARD_TABLE } from "./tables.ts";
import { FX_COVERAGE_FLOOR } from "../constants.ts";

/** The catalog's non-token cards, in catalog order, less the Battlegrounds rewrites, which wear another's entry (R9249053). */
const CARDS = Object.keys(CATALOG).filter((id) => CATALOG[id]?.token !== true && CATALOG[id]?.lookOf === undefined);

/**
 * The census `CARDS` holds: 634 before Stinkyscape+ shipped its 166 (#3596), then 800 before the Infinite
 * Assault's first part (#4577) added its 24, held but each with its table entry, as every catalog card has,
 * then 1040 before the foundation (#4602) added its 216, and 1040 before the held Felinors vs Humans set
 * (tracker #5220) added its 197, each with its table entry too (R5264500), and 1237 before the held
 * Stinkyscape++ set (tracker #5676) added its 43, each with its table entry too (#5689), and 1280 before the held
 * Vainglorious set (tracker #5865) added its 91, each with its table entry too (R5865100), and 1371 before the
 * complete list's foundation (#7758) added its 128, each with its table entry too (R7758000), and 1499 before the
 * held Puzzle Box set (#8363) added its 16, each with its table entry too (R8363000), 1515 before its four that hurt
 * their own side (#9269), 1519 before the held Battlegrounds set's two new Humans and Felinors (#9251), 1521
 * before its two new Plagiarized Units and two tribeless ones (#9252), 1525 before its five new Fleet and
 * Beast cards (#9253), 1530 before the Puzzle Box's six that answer a Death (#9689), 1536 before the
 * Battlegrounds set's five new backrow cards (#9254), 1541 before Vainglorious+ (#9663) added its 22, and
 * 1563 before the Puzzle Box's twelve that bend the board (#9983), 1575 before Jlore Jlards' first 13 (#10370), and
 * 1588 before its other 27 from the document (#10371, #10372).
 */
const NON_TOKEN_CARDS = 1615;

/** A Spell part's own moments are the Starship's, not the card's: its entry stays `none` (R2801000). */
const STARSHIP_PART_NONE = "none: Starship part";

describe("R2803000 the audit's coverage", () => {
  it("R2803000 at least half of non-token cards animate", () => {
    expect(CARDS).toHaveLength(NON_TOKEN_CARDS);
    expect(FX_CARD_TABLE.size).toBe(Object.keys(CATALOG).length);
    const drawn = CARDS.filter((id) => entryOf(id).kind !== "none");
    expect(drawn.length).toBeGreaterThanOrEqual(Math.ceil(FX_COVERAGE_FLOOR * CARDS.length));
  });

  it("R2803000 every Spell, Field Spell, Trap and Field Trap has a cast", () => {
    for (const id of CARDS) {
      const type = CATALOG[id]?.type;
      if (type !== "Spell" && type !== "Field Spell" && type !== "Trap" && type !== "Field Trap") continue;
      const entry = entryOf(id);
      if (entry.kind === "bespoke" || entry.kind === "setPiece") continue;
      if (entry.kind === "hooks" && entry.hooks.cast !== undefined) continue;
      // R3332000: a Field Spell's play is its landing, which its own entrance draws.
      if (entry.kind === "hooks" && type === "Field Spell" && entry.entrance !== undefined) continue;
      expect(entry.kind === "none" ? `none: ${entry.reason}` : entry.kind, `${id} (${String(type)})`).toBe(STARSHIP_PART_NONE);
    }
  });

  it("R2803000 every Field Spell wears an aura", () => {
    const fields = CARDS.filter((id) => CATALOG[id]?.type === "Field Spell");
    expect(fields.length).toBeGreaterThan(0);
    for (const id of fields) {
      const entry = entryOf(id);
      // R3400000: a `{ bespoke }` may wear it (R3389000: Classic's Field Spells' signatures; R3402000: Core's;
      // R3405001: Meditative's; R3395000: Stinkyscape's three).
      expect(entryAura(entry), id).toBeDefined();
    }
  });

  it("R3389000 every Field Spell whose entry is a recipe wears its aura beside it", () => {
    const recipes = CARDS.filter((id) => CATALOG[id]?.type === "Field Spell" && entryOf(id).kind === "bespoke");
    // R3402000: Core's Combo-Index and Heroic Power too.
    // R3407000: and Stinkyscape part two's Job Application, Alteran Reach and Sanctum.
    // R3405001: Meditative's eight signature Field Spells with a recipe (The Cane's is its entrance alone).
    // R3399000: and Classic+'s Claude's Datacenter (its three token Field Spells are no card of the census).
    // R3395000: and Stinkyscape's three, The Greatest Heist, Rod of Ages and The Narcor Project.
    // Stinkyscape+'s (#3596) wear hooks beside their auras, so none of them is a recipe.
    expect(recipes).toEqual([
    "core-093",
    "core-098",
    "classic-004",
    "classic-007",
    "classic-028",
    "classic-090",
    "classicplus-078",
      "meditative-007",
      "meditative-011",
      "meditative-026",
      "meditative-040",
      "meditative-063",
      "meditative-071",
      "meditative-075",
      "meditative-080",
      "stinkyscape-007",
      "stinkyscape-016",
      "stinkyscape-039",
      "stinkyscape-112",
      "stinkyscape-148",
      "stinkyscape-152",
      // Issue #8566: Vainglorious #200 In Pursuit of Arcane Dust's Disenchant, Jogg's box's opening.
      "vainglorious-200",]);
    for (const id of recipes) expect(entryAura(entryOf(id)), id).toBeDefined();
  });

  it("R3332000 every entrance is a Unit's or a Field Spell's, every takeover a Mythic's and every signature a Legendary's or a Mythic's", () => {
    for (const id of Object.keys(CATALOG)) {
      const entry = entryOf(id);
      if (entry.kind === "none") continue;
      const def = CATALOG[id];
      const rarity = def?.printedRarity ?? def?.rarity;
      if (entry.entrance !== undefined) expect(["Unit", "Field Spell"], `${id} entrance`).toContain(def?.type);
      if (entry.takeover !== undefined) expect(rarity, `${id} takeover`).toBe("Mythic");
      if (entry.signature === true) expect(["Legendary", "Mythic"], `${id} signature`).toContain(rarity);
    }
  });
});
