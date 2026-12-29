// The words on a fight's board (R9952002): the mode's own, for cards that go by the card game's ids.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardView } from "@jackioh/shared";

import { liveFace } from "../../game/faces.ts";
import { bgContent } from "../content.ts";
import { bgFace, bgLookup } from "../face.ts";

/** As the engine lists a card on a side of the board. */
const listed = (defId: string, radiant: boolean): CardView => ({ instanceId: "c1", defId, radiant, cost: 1 }) as unknown as CardView;

describe("the words on a fight's board", () => {
  it("R9952002 every card of the mode reads as in the shop, in each language, with its catalog card's art", () => {
    const { units, backrow } = bgContent();
    for (const locale of ["en", "zh-CN"] as const) {
      const lookup = bgLookup(locale);
      for (const entry of [...Object.values(units), ...Object.values(backrow)]) {
        for (const radiant of [false, true]) {
          const info = lookup(entry.def, radiant);
          if (info === undefined) throw new Error(entry.id);
          const shop = bgFace({ id: entry.id, radiant }, locale);
          const face = liveFace(info, listed(entry.def, radiant), {}, locale);
          expect(face.name, entry.id).toBe(shop?.name);
          expect(face.text.full, entry.id).toBe(shop?.text.full);
          expect(face.glossary.map(({ rule }) => rule), entry.id).toEqual(expect.arrayContaining(shop?.glossary.map(({ rule }) => rule) ?? []));
          expect(face.tagChips, entry.id).toEqual(shop?.tagChips);
          expect({ tier: face.tier, cost: face.cost }, entry.id).toEqual({ tier: shop?.tier, cost: shop?.cost });
          expect(face.defId).toBe(entry.def);
        }
      }
    }
  });

  it("R9952002 a card the mode has no entry for reads as its own", () => {
    const { units, backrow, spells } = bgContent();
    const known = new Set([units, backrow, spells].flatMap((kind) => Object.values(kind).map(({ def }) => def)));
    const other = Object.keys(CATALOG).find((id) => !known.has(id));
    if (other === undefined) throw new Error("the mode has every card");
    expect(bgLookup("en")(other, false)?.def).toEqual(CATALOG[other]);
  });
});
