// `faceModel`, pure against the real catalog (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface B `model.ts`, B7–B9).
// "Printed" is the face shown (`def.radiant` when radiant, else `def.base`); an embiggen card's base
// price counts as its printed cost. A missing printed value always gives "base".

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { GLITCH_DEF_ID } from "@jackioh/engine/config";
import { fillParams, type CardDef, type CardFace, type Keyword, type Tag } from "@jackioh/shared";

import { fusedDef } from "../test/fixtures.ts";
import { DORMANT_STARSHIP_ID, DORMANT_STARSHIP_NAME } from "./fused.ts";
import { ALL_TRIBES, foilFor, frameRarity } from "./frame.ts";
import { faceModel, type FaceModel, type FaceSource } from "./model.ts";
import { legacyText, markedText, termsIn } from "../test/faceData.ts";
import { keywordLineOrder } from "../wasm/index.ts";
import { def } from "../test/catalog.ts";
import { withoutHeroicOptions } from "../test/heroicText.ts";

/** R4747000: `keywords` in the keyword line's one order, as the face model sorts them; a kind with no place keeps its own order after the rest. */
function inLineOrder(keywords: readonly Keyword[]): Keyword[] {
  const order = keywordLineOrder();
  const rank = (keyword: Keyword): number => {
    const at = order.indexOf(keyword.kind);
    return at < 0 ? order.length : at;
  };
  return [...keywords].sort((a, b) => rank(a) - rank(b));
}

const DEFS: readonly CardDef[] = Object.values(CATALOG);
const UNKNOWN_ID = "core-999";
const CONCEALED_TEXT = "???";
const VANILLA_TEXT = "Vanilla: its text is gone";

/** The tags the frame prints for a card with `tags`, as the face model answers (R1162). */
function frameTags(tags: Tag[]): string[] {
  const base = def("core-001");
  return faceModel({ defId: "t-tags", def: { ...base, id: "t-tags", tags }, radiant: false }).tagChips.map((chip) => chip.tag);
}

function face(id: string, radiant: boolean, extra: Partial<FaceSource> = {}): FaceModel {
  return faceModel({ defId: id, def: def(id), radiant, ...extra });
}

function live(attack: number, health: number, maxHealth: number): NonNullable<FaceSource["live"]> {
  return { attack, health, maxHealth, keywords: [] };
}

function printed(card: CardDef, radiant: boolean): CardFace {
  return radiant ? card.radiant : card.base;
}

/* B7 */

describe("B7: faceModel copies the def and picks the face", () => {
  it("B7 a base unit face: name, type, tags, rarity, printed stats, keywords, and no radiant clause", () => {
    const f = face("core-020", false);
    expect(f).toMatchObject({
      defId: "core-020",
      known: true,
      name: "Pointmaster",
      type: "Unit",
      tags: ["Human"],
      rarity: "Common",
      index: "20",
      set: "Core",
      radiant: false,
    });
    expect(f.stats).toEqual({ attack: 6, health: 1, maxHealth: 1, attackTone: "base", healthTone: "base" });
    expect(f.keywords).toEqual([{ kind: "Rush" }, { kind: "First Strike" }]);
    expect(legacyText(f.text)).toEqual({ full: "Rush, First Strike", marks: [] });
  });

  it("B7 a radiant face takes stats and keywords from def.radiant, and its keyword list replaces the base one", () => {
    const f = face("core-011", true);
    expect(f.radiant).toBe(true);
    expect(f.stats).toEqual({
      attack: 6,
      health: 6,
      maxHealth: 6,
      attackTone: "base",
      healthTone: "base",
      grew: { attack: true, health: true },
    });
    expect(f.keywords).toEqual([{ kind: "Charge" }, { kind: "First Strike" }]);
    // The catalog prints the radiant face whole, so base's Rush is not printed on it (R277).
    expect(f.text.full).toBe("Charge, First Strike");
    expect(markedText(f.text.full, legacyText(f.text).marks)).toEqual(["Charge"]);
  });

  it("B7 a base face prints its base text and marks nothing, even when the radiant text differs", () => {
    const f = face("core-002", false);
    expect(def("core-002").radiant.text).not.toBe(def("core-002").base.text);
    expect(legacyText(f.text)).toEqual({ full: "Cry: Destroy an enemy non-Human Unit. Overload (1).", marks: [] });
  });

  it("R277 a radiant face that adds a keyword marks just the keyword (core-020)", () => {
    const f = face("core-020", true);
    expect(f.text.full).toBe("Rush, First Strike, Divine Shield");
    expect(markedText(f.text.full, legacyText(f.text).marks)).toEqual(["Divine Shield"]);
    expect(f.stats?.attack).toBe(12);
    expect(f.stats?.maxHealth).toBe(2);
  });

  it("R277 a face whose base text is empty marks the whole radiant text (core-t-felinor, core-t-bread)", () => {
    const f = face("core-t-felinor", true);
    expect(legacyText(f.text)).toEqual({ full: "Rush", marks: [{ start: 0, end: 4 }] });
    expect(f.stats).toEqual({
      attack: 2,
      health: 2,
      maxHealth: 2,
      attackTone: "base",
      healthTone: "base",
      grew: { attack: true, health: true },
    });
    expect(legacyText(face("core-t-bread", true).text)).toEqual({ full: "Armor X", marks: [{ start: 0, end: 7 }] });
    expect(legacyText(face("core-t-bread", false).text)).toEqual({ full: "", marks: [] });
  });

  it("B7 every catalog card, both faces: identity copied from the def, keywords and stats from the printed face", () => {
    for (const card of DEFS) {
      for (const radiant of [false, true]) {
        const where = `${card.id} radiant=${String(radiant)}`;
        const f = face(card.id, radiant);
        const shown = printed(card, radiant);

        expect(f.defId, where).toBe(card.id);
        expect(f.known, where).toBe(true);
        expect(f.name, where).toBe(card.name);
        // B2.7: a face with its own type is drawn as that type (Classic+ #22's Radiant Field Trap).
        expect(f.type, where).toBe(shown.type ?? card.type);
        expect(f.tags, where).toEqual(card.tags);
        expect(f.rarity, where).toBe(card.rarity);
        expect(f.index, where).toBe(card.index);
        expect(f.set, where).toBe(card.set);
        expect(f.radiant, where).toBe(radiant);
        // R4747000: the printed keywords, in the keyword line's one order.
        expect(f.keywords, where).toEqual(inLineOrder(shown.keywords));
        // Each face prints its own catalog text whole, its `{key}` numbers filled in (B3.4 rule 5); only
        // a radiant face marks anything (R277).
        expect(f.text.full, where).toBe(withoutHeroicOptions(fillParams(card, radiant ? "radiant" : "base")));
        if (!radiant) expect(legacyText(f.text).marks, where).toEqual([]);

        // B3.1 rule 1: an Animated face that prints stats shows them, the stats of the Unit it becomes
        // (R2280000: one may print none, Stinkyscape #16 and Classic+ #74).
        const animated = shown.keywords.some((keyword) => keyword.kind === "Animated" || keyword.kind === "Animated on your turn");
        if (card.type === "Unit" || (animated && shown.attack !== undefined)) {
          expect(f.stats, where).toEqual({
            attack: shown.attack,
            health: shown.health,
            maxHealth: shown.health,
            attackTone: "base",
            healthTone: "base",
            ...(radiant
              ? {
                  grew: {
                    attack: (card.radiant.attack ?? 0) > (card.base.attack ?? 0),
                    health: (card.radiant.health ?? 0) > (card.base.health ?? 0),
                  },
                }
              : {}),
          });
        } else {
          expect(f.stats, where).toBeNull();
        }
      }
    }
  });

  it("R923 in play a face lists the view's tags; outside play the definition's", () => {
    expect(face("core-020", false).tags).toEqual(["Human"]);
    // MD-B15: a granted tag is part of the card.
    expect(face("core-020", false, { inPlay: {}, tags: ["Human", "CN"] }).tags).toEqual(["Human", "CN"]);
    expect(face("core-020", false, { inPlay: {} }).tags).toEqual(["Human"]);
  });

  it("B7 non-units have null stats: Spell, Field Spell, Trap, Field Trap", () => {
    for (const id of ["core-005", "core-006", "core-041", "core-018"]) {
      expect(face(id, false).stats, id).toBeNull();
      expect(face(id, true).stats, id).toBeNull();
    }
  });

  it("B7 live stats and live keywords replace the printed ones", () => {
    const f = face("core-011", false, {
      live: { attack: 9, health: 4, maxHealth: 5, keywords: [{ kind: "Taunt" }, { kind: "Armor", n: 2 }] },
    });
    expect(f.stats?.attack).toBe(9);
    expect(f.stats?.health).toBe(4);
    expect(f.stats?.maxHealth).toBe(5);
    expect(f.keywords).toEqual([{ kind: "Taunt" }, { kind: "Armor", n: 2 }]);
  });

  it("B7 live keywords that are empty clear the printed keywords", () => {
    const f = face("core-056", false, { live: live(3, 2, 2) });
    expect(def("core-056").base.keywords).not.toHaveLength(0);
    expect(f.keywords).toEqual([]);
  });

  it("B7 with no def: known is false, the fallback name and type are used, rarity, index and set are null", () => {
    const f = faceModel({ defId: UNKNOWN_ID, name: "Mystery", type: "Trap", radiant: false });
    expect(f.defId).toBe(UNKNOWN_ID);
    expect(f.known).toBe(false);
    expect(f.name).toBe("Mystery");
    expect(f.type).toBe("Trap");
    expect(f.rarity).toBeNull();
    expect(f.index).toBeNull();
    expect(f.set).toBeNull();
    expect(f.stats).toBeNull();
    expect(f.keywords).toEqual([]);
    expect(legacyText(f.text)).toEqual({ full: "", marks: [] });
  });

  it("B7 with a def present, the def's name wins over the CardInfo name fallback", () => {
    const f = faceModel({ defId: "core-002", def: def("core-002"), name: "Wrong", radiant: false });
    expect(f.name).toBe("Speciesist");
    expect(f.known).toBe(true);
  });
});

/* Radiant text */

// R277: the catalog carries each Radiant face's whole text (§8's cell written out), and the face marks
// what the base text lacks. These pin it on real cards; radiantDiff.test.ts proves the diff.

function marksOf(id: string): string[] {
  const f = face(id, true);
  return markedText(f.text.full, legacyText(f.text).marks);
}

describe("R277: a Radiant face prints its whole text and marks what differs from the base", () => {
  it("R277 a changed number is the only mark (core-044, core-053, core-013, core-047)", () => {
    expect(face("core-044", true).text.full).toBe("Pierce\nDeal 8 damage. Exile this.");
    expect(marksOf("core-044")).toEqual(["8"]);
    expect(marksOf("core-053")).toEqual(["60"]);
    expect(marksOf("core-013")).toEqual(["4"]);
    expect(marksOf("core-047")).toEqual(["40"]);
  });

  it("R277 a keyword line prints the radiant form's whole list and marks what it adds (core-056, core-025, core-019)", () => {
    const jilliax = face("core-056", true);
    expect(jilliax.text.full).toBe("Rush, Taunt, Lifesteal, Divine Shield, Reborn\nEmbiggened (+1): Equip.");
    expect(marksOf("core-056")).toEqual(["Reborn"]);
    expect(marksOf("core-025")).toEqual(["Reborn"]);
    expect(marksOf("core-019")).toEqual(["Immutable"]);
  });

  it("R277 an added clause is marked as one phrase (core-003, core-016, core-093)", () => {
    expect(marksOf("core-003")).toEqual(["Death: Summon a base Right-house defender"]);
    expect(marksOf("core-016")).toEqual(["and the Units adjacent to it"]);
    expect(marksOf("core-093")).toEqual(["Start of turn: Add a Combo-Fodder to your hand"]);
  });

  it("R277 a word the radiant face drops is simply absent, and case alone marks nothing (core-067, core-017)", () => {
    expect(face("core-067", true).text.full).not.toContain("Cost (1)");
    expect(marksOf("core-067")).toEqual(["Radiant"]);
    // "Bounce all Units" reappears lower-case inside the radiant Choose one.
    expect(marksOf("core-017").join(" | ")).not.toContain("Bounce all Units");
  });

  it("R277 every catalog radiant face prints its catalog text and marks at least one stretch the base text lacks", () => {
    // #55 Lava Golem's Radiant face is its base text less the drawback, so its text adds nothing to
    // mark; its doubled stats are what R277 marks on it. Classic+ #5 and Classic+ #34
    // drop words too (Classic #28 did until issue #4440's "+2 mana per turn" gave it a mark, Classic #60 until issue #7203's "(2) less"), as do Meditative #89 Jlarna's (R1225), #22.1 Fortify Mind's (R862),
    // #47 饕餮's (less "then Freeze this.", issue #3996) (#48 Tranquility's did, R1021, until issue #4665's "Replenish 2
    // mana" marked it; Training Grounds #50 Legacy: Glowy Jelly Bean's did, issue #4665, until issue #6510's "Make 2 cards"
    // marked it), Classic #29 Book of Vital Kill's, Meditative+ #11, #12 and #13's
    // Living Potions, the Stinkyscape set's #9 Ticketed, its #23 and #24 Warp Disruptors (less Brittle and Dormant,
    // issue #6510) and Core #79 Twinspell, whose Radiant face drops
    // "Then this goes to the graveyard." (R3044000), Stinkyscape+ #31, #72, #73 and #85 (§8.12) and
    // Classic+ #73.1 Classic Golem, less "Radiant" since issue #4292, and the Infinite Assault's #36, #86, #94,
    // #166 and #189 (§8.13), and the held Felinors vs Humans' #37, #85, #86, #112.1, #115, #143, #161 and #186
    // (§8.14), and the held Vainglorious' #4.1, #63, #129, #130, #138 and #142 to #144 (§8.16) (radiantDiff.test.ts names all forty-one;
    // #149 Wildar's Radiant face adds "It costs (0)." (#2657), a mark, no deletion).
    const pureDeletions = new Set([
      "core-055",
      "core-079",
      "classic-029",
      "classicplus-005",
      "classicplus-034",
      "meditative-022-1",
      "meditative-047",
      "meditative-089",
      "meditativeplus-011",
      "meditativeplus-012",
      "meditativeplus-013",
      "stinkyscape-009",
      "stinkyscape-023",
      "stinkyscape-024",
      "traininggrounds-031",
      "stinkyscapeplus-031",
      "stinkyscapeplus-072",
      "stinkyscapeplus-073",
      "stinkyscapeplus-085",
      "felinorsvshumans-037",
      "felinorsvshumans-085",
      "felinorsvshumans-086",
      "felinorsvshumans-112-1",
      "felinorsvshumans-143",
      "felinorsvshumans-161",
      "felinorsvshumans-186",
      "infiniteassault-036",
      "infiniteassault-086",
      "infiniteassault-094",
      "infiniteassault-166",
      "infiniteassault-189",
      "vainglorious-004-1",
      "vainglorious-063",
      "vainglorious-129",
      "vainglorious-130",
      "vainglorious-138",
      "vainglorious-142",
      "vainglorious-143",
      "vainglorious-144",
    ]);
    for (const card of DEFS) {
      const f = face(card.id, true);
      expect(f.text.full, card.id).toBe(withoutHeroicOptions(fillParams(card, "radiant")));
      if (fillParams(card, "radiant") === fillParams(card, "base") || pureDeletions.has(card.id)) {
        expect(legacyText(f.text).marks, card.id).toEqual([]);
        continue;
      }
      expect(legacyText(f.text).marks.length, `${card.id} marks nothing`).toBeGreaterThan(0);
      const printed = termsIn(f.text.full);
      for (const keyword of card.radiant.keywords) {
        expect(printed, `${card.id} never prints its radiant keyword ${keyword.kind}`).toContain(keyword.kind);
      }
    }
  });
});

/* B8 */

describe("B8: faceModel cost", () => {
  it("B8 a live cost below the printed price is down, above is up, equal is base", () => {
    expect(face("core-004", false, { liveCost: 0 }).cost).toEqual({ text: "0", value: "0", tone: "down", alt: null });
    expect(face("core-004", false, { liveCost: 3 }).cost).toEqual({ text: "3", value: "3", tone: "up", alt: null });
    expect(face("core-004", false, { liveCost: 1 }).cost).toEqual({ text: "1", value: "1", tone: "base", alt: null });
  });

  it("B8 with no live cost the gem shows the printed price, tone base, and value equals text", () => {
    const cost = face("core-054", false).cost;
    expect(cost).toEqual({ text: "4", value: "4", tone: "base", alt: null });
  });

  it("B8 an X card shows X while value carries the live number, and its tone is always base", () => {
    for (const liveCost of [0, 1, 5, 12]) {
      expect(face("core-024", false, { liveCost }).cost, `X at ${liveCost}`).toEqual({
        text: "X",
        value: String(liveCost),
        tone: "base",
        alt: null,
      });
    }
    expect(face("core-074", true, { liveCost: 3 }).cost.tone).toBe("base");
    expect(face("classic-087", false, { liveCost: 2 }).cost.text).toBe("X");
  });

  it("B8 an X card with no live cost has text and value X", () => {
    expect(face("core-024", false).cost).toEqual({ text: "X", value: "X", tone: "base", alt: null });
  });

  it("R1848003 an X card whose X is set prints the set X on its gem", () => {
    // Stinkyscape #102 Book of No-No Words' copies: the view's `fixedX` is the price.
    for (const fixedX of [1, 2, 3, 4]) {
      expect(face("core-024", false, { liveCost: fixedX, fixedX }).cost, `X set at ${fixedX}`).toEqual({
        text: String(fixedX),
        value: String(fixedX),
        tone: "base",
        alt: null,
      });
    }
    expect(face("core-024", false, { liveCost: 2 }).cost.text).toBe("X");
  });

  it("B8 an embiggen card shows its base price, with alt set to the embiggen price", () => {
    expect(face("core-059", false).cost).toEqual({ text: "1", value: "1", tone: "base", alt: "4" });
    expect(face("core-059", false, { liveCost: 1 }).cost).toEqual({ text: "1", value: "1", tone: "base", alt: "4" });
    expect(face("core-084", true).cost.alt).toBe("4");
  });

  it("R1181003 the second badge shows the view's embiggenCost", () => {
    // Meditative+ #23 Enormous Elderberry's "its Embiggened version costs (0)" through v0.6.8d (since
    // #4350 the normal price, R4350000), and Mountaintop Garden's dearer price: the view prices the
    // Embiggened version.
    expect(face("core-084", false, { liveCost: 2, liveEmbiggenCost: 0 }).cost).toEqual({ text: "2", value: "2", tone: "base", alt: "0" });
    expect(face("core-059", false, { liveCost: 2, liveEmbiggenCost: 4 }).cost.alt).toBe("4");
    expect(face("core-059", false, { liveEmbiggenCost: 6 }).cost.alt).toBe("6");
  });

  it("R5109001 under a discount the second badge is the view's embiggenCost, the Embiggened version's realized price", () => {
    // A discount of 3 on a 2 embiggen 4: the engine prices (0) and (0) plus the premium of 2.
    expect(face("core-059", false, { liveCost: 0, liveEmbiggenCost: 2 }).cost).toEqual({ text: "0", value: "0", tone: "down", alt: "2" });
    expect(face("core-059", false, { liveCost: 3, liveEmbiggenCost: 5 }).cost).toEqual({ text: "3", value: "3", tone: "up", alt: "5" });
  });

  it("B8 an embiggen card's gem shows the view's live number, toned against its base price, and drops the embiggen price the view does not give", () => {
    // /fullsend's "your cards cost 1 less" makes one cost 0 in hand: the gem says 0, not 1.
    expect(face("core-059", false, { liveCost: 0 }).cost).toEqual({ text: "0", value: "0", tone: "down", alt: null });
    expect(face("core-059", false, { liveCost: 3 }).cost).toEqual({ text: "3", value: "3", tone: "up", alt: null });
    expect(face("core-084", false, { liveCost: 0 }).cost).toEqual({ text: "0", value: "0", tone: "down", alt: null });
  });

  it("B8 an embiggen card on the field that was paid its embiggen price shows that price, neutral", () => {
    // Played at 4 into the backrow, CardView.cost is 4: the gem says 4 in the base tone, never a red 2.
    expect(face("core-059", false, { liveCost: 4 }).cost).toEqual({ text: "4", value: "4", tone: "base", alt: null });
    expect(face("core-059", true, { liveCost: 4 }).cost).toEqual({ text: "4", value: "4", tone: "base", alt: null });
  });

  it("B8 whenever there is a live cost the gem shows it, for every catalog card that is not X", () => {
    for (const card of DEFS) {
      // Glitch's gem shows glyphs whatever it costs (glitch.test.tsx).
      if (card.cost === "X" || card.id === GLITCH_DEF_ID) continue;
      for (const liveCost of [0, 1, 4, 7]) {
        expect(face(card.id, false, { liveCost }).cost.text, `${card.id} at ${String(liveCost)}`).toBe(String(liveCost));
      }
    }
  });

  it("B8 a card that is neither X nor embiggen has no alt", () => {
    for (const id of ["core-004", "core-024", "core-100", "core-t-bread"]) {
      expect(face(id, false, { liveCost: 0 }).cost.alt, id).toBeNull();
    }
  });

  it("B8 the radiant face keeps the printed cost", () => {
    expect(face("core-019", true, { liveCost: 3 }).cost.tone).toBe("base");
    expect(face("core-019", true, { liveCost: 2 }).cost.tone).toBe("down");
    expect(face("core-019", true).cost.text).toBe("3");
  });

  it("B8 Ceaseless Void at 0 against its printed 100 is down", () => {
    expect(face("core-100", false, { liveCost: 0 }).cost).toEqual({ text: "0", value: "0", tone: "down", alt: null });
    expect(face("core-100", false).cost.text).toBe("100");
  });

  it("B8 an unknown card's cost tone is always base", () => {
    const cost = faceModel({ defId: UNKNOWN_ID, radiant: false, liveCost: 7 }).cost;
    expect(cost.tone).toBe("base");
    expect(cost.value).toBe("7");
    expect(cost.text).toBe("7");
    expect(cost.alt).toBeNull();
  });
});

/* B9 */

describe("B9: faceModel stat tones", () => {
  // core-013 Jlockeed Shredder-10 prints 4/6 on its base face and 8/12 on its radiant one (6/8 and 12/16 until #3837,
  // 5/7 and 10/14 until #3996).
  const ID = "core-013";

  it("B9 attack above the printed face is buffed, below is reduced, equal is base", () => {
    expect(face(ID, false, { live: live(5, 10, 10) }).stats?.attackTone).toBe("buffed");
    expect(face(ID, false, { live: live(3, 10, 10) }).stats?.attackTone).toBe("reduced");
    expect(face(ID, false, { live: live(4, 10, 10) }).stats?.attackTone).toBe("base");
    expect(face(ID, false, { live: live(0, 10, 10) }).stats?.attackTone).toBe("reduced");
  });

  it("B9 at full health, max health above the printed health is buffed, below is reduced, equal is base", () => {
    expect(face(ID, false, { live: live(4, 12, 12) }).stats?.healthTone).toBe("buffed");
    expect(face(ID, false, { live: live(4, 5, 5) }).stats?.healthTone).toBe("reduced");
    expect(face(ID, false, { live: live(4, 6, 6) }).stats?.healthTone).toBe("base");
  });

  it("B9 health below max health is damaged, whatever max health is", () => {
    expect(face(ID, false, { live: live(6, 9, 10) }).stats?.healthTone).toBe("damaged");
    expect(face(ID, false, { live: live(6, 11, 12) }).stats?.healthTone).toBe("damaged");
    expect(face(ID, false, { live: live(6, 3, 9) }).stats?.healthTone).toBe("damaged");
    expect(face(ID, false, { live: live(6, 0, 10) }).stats?.healthTone).toBe("damaged");
  });

  it("B9 live stats are what the stats carry", () => {
    expect(face(ID, false, { live: live(3, 2, 5) }).stats).toEqual({
      attack: 3,
      health: 2,
      maxHealth: 5,
      attackTone: "reduced",
      healthTone: "damaged",
    });
  });

  it("B9 a radiant card's tones compare with the radiant face", () => {
    expect(face(ID, true, { live: live(8, 12, 12) }).stats).toMatchObject({ attackTone: "base", healthTone: "base" });
    expect(face(ID, false, { live: live(8, 12, 12) }).stats).toMatchObject({ attackTone: "buffed", healthTone: "buffed" });
    expect(face(ID, true, { live: live(4, 6, 6) }).stats).toMatchObject({ attackTone: "reduced", healthTone: "reduced" });
  });

  it("B9 with no def (an unknown card) both tones are base", () => {
    const f = faceModel({ defId: UNKNOWN_ID, type: "Unit", radiant: false, live: live(5, 9, 9) });
    expect(f.known).toBe(false);
    expect(f.stats).toEqual({ attack: 5, health: 9, maxHealth: 9, attackTone: "base", healthTone: "base" });
  });

  it("B9 a printed face with no stats gives base for both tones", () => {
    const bare: CardDef = {
      ...def(ID),
      base: { keywords: [], text: "" },
      radiant: { keywords: [], text: "" },
    };
    const f = faceModel({ defId: bare.id, def: bare, radiant: false, live: live(3, 5, 5) });
    expect(f.stats).toEqual({ attack: 3, health: 5, maxHealth: 5, attackTone: "base", healthTone: "base" });
  });

  it("B9 printed stats with no live numbers give base tones and health equal to max health", () => {
    const f = face("core-022", true);
    // R277: a printed radiant face also says which stats it raised over the base face's.
    expect(f.stats).toEqual({
      attack: 8,
      health: 12,
      maxHealth: 12,
      attackTone: "base",
      healthTone: "base",
      grew: { attack: true, health: true },
    });
  });
});

/* faces in play (§10.10) */

describe("a face in play is the card as the view says it stands; the collection's is the card as printed", () => {
  it("a face with no `inPlay` is the collection's: printed text, no marks, nothing held beside it", () => {
    const f = face("core-089", false);
    expect(f).toMatchObject({ inPlay: false, vanilla: false, gained: [], printed: null, values: [] });
    expect(f.text.full).toBe(def("core-089").base.text);
  });

  it("R243 a hand Corpse Eater shows the stats it has grown to, toned as a buff (#89)", () => {
    const f = face("core-089", false, { liveCost: 4, inPlay: { handStats: { attack: 9, health: 11 } } });
    expect(f.stats).toEqual({ attack: 9, health: 11, maxHealth: 11, attackTone: "buffed", healthTone: "buffed" });
    // Its text and keywords are still the card's own: a meal changes numbers, not words.
    expect(f.text.full).toBe(def("core-089").base.text);
    expect(f.keywords).toEqual(inLineOrder(def("core-089").base.keywords));
    expect(f.printed).toBeNull();
    expect(face("core-089", false).stats).toMatchObject({ attack: 2, health: 2 });
  });

  it("R243 a hand Unit at its printed stats reads base, on the radiant face too", () => {
    const f = face("core-089", true, { inPlay: { handStats: { attack: 4, health: 4 } } });
    expect(f.stats).toMatchObject({ attackTone: "base", healthTone: "base" });
  });

  it("R752 a Heroic Power in play prints only the power it rolled, and its (1) on the gem", () => {
    // R752: the card costs (1) since issue #3996, (0) before.
    const f = face("core-098", false, { liveCost: 1, inPlay: { power: { name: "recruit" } } });
    // R3551002: each power costs (1) less than through v0.5.13g.
    expect(legacyText(f.text)).toEqual({ full: "Indestructible\nExpedition Map\nActivate: Spend (2): Recruit a permanent.", marks: [] });
    expect(f.cost).toEqual({ text: "1", value: "1", tone: "base", alt: null });
    for (const other of ["one of 14 powers", "Felinor Token", "Discover a Unit", "Life Tap"]) {
      expect(f.text.full).not.toContain(other);
    }
    // The printed list of fourteen is held beside it for the inspect overlays.
    expect(f.printed?.full).toBe(fillParams(def("core-098"), "base"));
  });

  it("R752 a radiant Heroic Power prints its rolled power's Radiant words and name, marked against the base", () => {
    const f = face("core-098", true, { liveCost: 0, inPlay: { power: { name: "armor" } } });
    expect(f.text.full).toBe("Indestructible\nTank Up\nActivate: Spend (0): Your hero gains 2 Armor."); // R3551002, R5183001
    // R277: the rolled power is marked against the same power's base words.
    expect(markedText(f.text.full, legacyText(f.text).marks).length).toBeGreaterThan(0);
    expect(f.printed?.full).toBe(fillParams(def("core-098"), "radiant"));
  });

  it("R2247000 an Anomaly Found! that holds a board prints its code in play, and its catalog text in the collection", () => {
    for (const [code, radiant] of [["FO", true], ["WH", false]] as const) {
      const f = face("stinkyscape-t-anomaly-found", radiant, { inPlay: { label: code } });
      expect(legacyText(f.text)).toEqual({ full: code, marks: [] });
    }
    expect(face("stinkyscape-t-anomaly-found", false).text.full).toContain("Replace your side of the field");
    expect(face("stinkyscape-t-anomaly-found", false, { inPlay: {} }).text.full).toContain("Replace your side of the field");
  });

  it("R754 Steady Shot's {shot} prints the card's number as the view gives it", () => {
    const f = face("core-098", true, { liveCost: 0, inPlay: { power: { name: "burn" }, params: { shot: 8 } } });
    expect(f.text.full).toContain("Activate: Spend (0): Deal 8 damage to the enemy hero."); // R3551002
    expect(face("core-098", false, { liveCost: 0, inPlay: { power: { name: "burn" } } }).text.full).toContain("Deal 2 damage");
  });

  it("R752 a Heroic Power in the collection keeps the list of fourteen and its (1) on the gem", () => {
    const f = face("core-098", false);
    expect(f.text.full).toContain("Discover one of 14 powers");
    expect(f.cost.text).toBe("1");
    // In play with no power named (one that has not rolled, R43), it prints the card as printed.
    expect(face("core-098", false, { inPlay: {} }).text.full).toContain("Discover one of 14 powers");
  });

  it("Call to Chaos reads ??? in play on both faces, and keeps no printed text beside it", () => {
    for (const radiant of [false, true]) {
      const f = face("core-095", radiant, { liveCost: 4, inPlay: {} });
      expect(legacyText(f.text), `radiant ${String(radiant)}`).toEqual({ full: CONCEALED_TEXT, marks: [] });
      expect(f.printed).toBeNull();
      expect(f).toMatchObject({ name: "Call to Chaos (Core Edition)", tags: ["Call to Chaos"], rarity: "Legendary" });
    }
  });

  it("Call to Chaos in the collection prints its real text, both faces", () => {
    expect(face("core-095", false).text.full).toBe(def("core-095").base.text);
    // R423: the Radiant face is three different random effects from the same list.
    expect(face("core-095", true).text.full).toContain("Three different random effects");
    expect(face("core-095", true).text.full).toContain("cast a random Call to Chaos");
  });

  it("R243 a Vanilla unit says its text is gone, and prints the keywords it still has as gained", () => {
    // #61's copy of #91 Fed Fauci: its printed Rush is gone; a granted Taunt stays (§6.3 Vanilla).
    const f = face("core-091", false, {
      live: { attack: 1, health: 6, maxHealth: 6, keywords: [{ kind: "Taunt" }] },
      inPlay: { vanilla: true },
    });
    expect(f.vanilla).toBe(true);
    expect(legacyText(f.text)).toEqual({ full: VANILLA_TEXT, marks: [] });
    expect(f.gained).toEqual([{ kind: "Taunt" }]);
    expect(f.printed === null ? null : legacyText(f.printed)).toEqual({ full: fillParams(def("core-091"), "base"), marks: [] });
  });

  it("a unit in play prints the keywords it has gained since it was printed, and only those", () => {
    // Pointmaster (Rush, First Strike) after a Plastic Surgery's Poisonous, in Defense Position (Taunt, Armor 1).
    const f = face("core-020", false, {
      live: {
        attack: 10,
        health: 5,
        maxHealth: 5,
        keywords: [{ kind: "Rush" }, { kind: "First Strike" }, { kind: "Poisonous" }, { kind: "Taunt" }, { kind: "Armor", n: 1 }],
      },
      inPlay: {},
    });
    // R4747000: in the keyword line's order, Taunt before Poisonous.
    expect(f.gained).toEqual([{ kind: "Taunt" }, { kind: "Poisonous" }, { kind: "Armor", n: 1 }]);
    expect(f.text.full).toBe("Rush, First Strike");
    expect(f.printed).toBeNull();
  });

  it("R243 R3941002 a fused definition prints its own name, tags, keywords, stats and its ingredients' text, one keyword line", () => {
    const fused = fusedDef([def("core-011"), def("core-089")]);
    const f = faceModel({ defId: fused.id, def: fused, radiant: false, liveCost: 4, inPlay: {} });
    expect(f).toMatchObject({ known: true, name: "Tempo Timmy + Corpse Eater", type: "Unit", tags: ["Human"] });
    // R3941002: Tempo Timmy's "Rush, First Strike" and Corpse Eater's "Brittle 1, Rush" print as one line, in
    // R4747000's order: the drawback Brittle before the combat keywords.
    const [, ...corpseEater] = def("core-089").base.text.split("\n");
    expect(f.text.full).toBe(["Brittle 1, Rush, First Strike", ...corpseEater].join("\n"));
    expect(f.keywords.map((keyword) => keyword.kind)).toEqual(["Brittle", "Rush", "First Strike"]);
    expect(f.stats).toMatchObject({ attack: 5, health: 5 });
  });

  it("R102 R277 R5049000 a radiant fused face marks each ingredient's radiant line against its own base line", () => {
    const fused = fusedDef([def("core-011"), def("core-002")]);
    const f = faceModel({ defId: fused.id, def: fused, radiant: true, inPlay: {} });
    // R5049000: each line its own ingredient's, filled with that ingredient's numbers (Speciesist's Overload).
    expect(f.text.full.split("\n")).toEqual([fillParams(def("core-011"), "radiant"), fillParams(def("core-002"), "radiant")]);
    // Tempo Timmy's Charge, and Speciesist's "all … Units", each against its own base line.
    expect(markedText(f.text.full, legacyText(f.text).marks)).toEqual(["Charge", "all", "Units"]);
  });

  it("R280 a face in play carries the values its view names; the collection's carries none", () => {
    const preview = [{ label: "Fib(cost+1)", value: 2 }];
    expect(face("core-031", false, { liveCost: 2, inPlay: { preview } }).values).toEqual(preview);
    expect(face("core-031", false).values).toEqual([]);
    // A card whose words in play are not its printed ones prints no value for a formula it hides.
    expect(face("core-095", false, { inPlay: { preview } }).values).toEqual([]);
  });

  it("R279 a face lists the cards its definition names, in the collection and in play", () => {
    expect(face("core-090", true).refs).toEqual(["core-090-1"]);
    expect(face("core-041", false, { inPlay: {} }).refs).toEqual(["core-t-sheep", "core-055"]);
    expect(face("core-002", false).refs).toEqual([]);
  });
});

describe("R3045000: a Starship keeps its hull's name", () => {
  const hull = def(DORMANT_STARSHIP_ID);
  const MINER = "stinkyscape-062";
  const BEAM = "stinkyscape-050";
  // The engine joins the names of a Starship's pieces onto the hull's: "Dormant Starship + Miner mk1 + Beam mk3".
  const once = fusedDef([hull, def(MINER)], 1);
  const twice = fusedDef([once, def(BEAM)], 2);
  const pieces = [{ defId: MINER, radiant: false }, { defId: BEAM, radiant: false }];

  it("R3045000 the hull's name is the catalog's, and a fusion's definition keeps the engine's joined name", () => {
    expect(hull.name).toBe(DORMANT_STARSHIP_NAME);
    expect(once.name).toBe("Dormant Starship + Miner mk1");
    expect(twice.name).toBe("Dormant Starship + Miner mk1 + Beam mk3");
  });

  it("R3045000 a fused Dormant Starship in play is named Dormant Starship", () => {
    for (const fused of [once, twice]) {
      const f = faceModel({ defId: fused.id, def: fused, radiant: false, inPlay: { starship: { pieces: pieces.length, name: null, list: pieces } } });
      expect(f.name).toBe("Dormant Starship");
      expect(f.starship).toMatchObject({ launched: false });
    }
  });

  it("R3045000 a launched Starship is named for the name it launched under", () => {
    const f = faceModel({ defId: twice.id, def: twice, radiant: false, inPlay: { starship: { pieces: 2, name: "Ember of Departure", list: pieces } } });
    expect(f.name).toBe("Ember of Departure");
    expect(f.starship).toMatchObject({ launched: true });
  });

  it("R3045000 in play the view says it is a Starship, so even a definition that hides its pieces is named for the hull", () => {
    const hidden = { ...twice, id: "t-9:#0123456789abcdef", ingredients: [{ defId: "t-8:#fedcba9876543210" }, { defId: BEAM }] };
    expect(faceModel({ defId: hidden.id, def: hidden, radiant: false, inPlay: { starship: { pieces: 2, name: null } } }).name).toBe("Dormant Starship");
    // With no view to say so, a definition that hides its pieces is named as the engine names it.
    expect(faceModel({ defId: hidden.id, def: hidden, radiant: false, inPlay: {} }).name).toBe(hidden.name);
  });

  it("R3045000 a fused definition holding the hull is named for it where no view says it is a Starship", () => {
    for (const fused of [once, twice]) {
      expect(faceModel({ defId: fused.id, def: fused, radiant: false, inPlay: {} }).name).toBe("Dormant Starship");
      expect(faceModel({ defId: fused.id, def: fused, radiant: true }).name).toBe("Dormant Starship");
    }
  });

  it("R3045000 the hull itself and every other fusion are named as they were", () => {
    expect(faceModel({ defId: hull.id, def: hull, radiant: false, inPlay: {} }).name).toBe("Dormant Starship");
    const joined = fusedDef([def("core-011"), def("core-020")]);
    expect(faceModel({ defId: joined.id, def: joined, radiant: false, inPlay: {} }).name).toBe(`${def("core-011").name} + Pointmaster`);
    expect(face("core-020", false).name).toBe("Pointmaster");
  });

  it("R5050000 a unit holding gear is named for the card it was equipped into", () => {
    const equipped = fusedDef([def(BEAM), def("core-020")]);
    expect(faceModel({ defId: equipped.id, def: equipped, radiant: false, inPlay: {} }).name).toBe("Pointmaster");
  });
});

describe("R503: a token's printed rarity", () => {
  it("R503 faceModel carries a token's printedRarity and frameRarity prefers it; rarity stays Token", () => {
    const top = face("classicplus-019-1", false);
    expect(top.rarity).toBe("Token");
    expect(top.printedRarity).toBe("Legendary");
    expect(frameRarity(top)).toBe("Legendary");
    expect(face("classicplus-065-5", true).printedRarity).toBe("Mythic");
  });

  it("R503 a card that prints no rarity of its own has none, and its frame is its rarity", () => {
    for (const id of ["core-002", "core-t-rush", "classicplus-t-ai-01"]) {
      const f = face(id, false);
      expect(f.printedRarity, id).toBeNull();
      expect(frameRarity(f), id).toBe(f.rarity);
    }
    const unknown = faceModel({ defId: "core-999", radiant: false });
    expect(unknown.printedRarity).toBeNull();
    expect(frameRarity(unknown)).toBeNull();
    // A face built by hand without the field reads as none.
    expect(frameRarity({ rarity: "Epic", printedRarity: null })).toBe("Epic");
  });
});

describe("R1162: All Tribes", () => {
  it("R1162 a card with every tribal tag prints All Tribes in their place; one missing a tribe prints its tags", () => {
    const tribes = ["Human", "Felinor", "KY", "CN", "Jlockeed"] as Tag[];
    expect(frameTags(tribes)).toEqual([ALL_TRIBES]);
    expect(frameTags([...tribes, "Quickdraw" as Tag])).toEqual([ALL_TRIBES, "Quickdraw"]);
    expect(frameTags(["Human", "Felinor", "KY", "CN"] as Tag[])).toEqual([
      "Human",
      "Felinor",
      "KY",
      "CN",
    ]);
    expect(frameTags([])).toEqual([]);
  });
});

describe("R2721000: the rarity foil", () => {
  it("R2721000 foilFor gives a Mythic face no foil while Rarity foil is off, and today's while it is on", () => {
    for (const id of ["core-096", "core-100"]) {
      const f = face(id, false);
      expect(foilFor(f, true, false), id).toBe("none");
      expect(foilFor(f, false, false), id).toBe("none");
      expect(foilFor(f, true, true), id).toBe("animated");
      expect(foilFor(f, false, true), id).toBe("static");
    }
  });

  it("R2721000 foilFor leaves a Legendary bare and a Radiant face foiled, whatever Rarity foil says", () => {
    const legendary = face("core-052", false);
    for (const animatedFoil of [true, false]) {
      for (const rarityFoil of [true, false]) {
        expect(foilFor(legendary, animatedFoil, rarityFoil)).toBe("none");
      }
    }
    for (const id of ["core-052", "core-096"]) {
      const radiant = face(id, true);
      for (const rarityFoil of [true, false]) {
        expect(foilFor(radiant, true, rarityFoil), `${id} rarityFoil=${String(rarityFoil)}`).toBe("animated");
        expect(foilFor(radiant, false, rarityFoil), `${id} rarityFoil=${String(rarityFoil)}`).toBe("static");
      }
    }
  });
});
