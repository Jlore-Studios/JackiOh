// R641's roster (portraits.ts): every portrait id resolves by name to its `PORTRAITS` card, and
// `portraitOrDefault` reads `null` and anything the roster does not know as `vanilla` (D5).

import { describe, expect, it } from "vitest";

import catalogJson from "@jackioh/cards/catalog.json";
import { PORTRAITS, PORTRAIT_IDS, portraitOrDefault, type PortraitId } from "@jackioh/shared";
import type { CardDef } from "@jackioh/shared";

import { portraitDefs } from "./portraits.ts";

const catalog = catalogJson as unknown as Record<string, CardDef>;

const ROSTER: Record<PortraitId, { cardName: string; defId: string }> = {
  vanilla: { cardName: "Mr. Vanilla", defId: "core-008" },
  gary: { cardName: "Gary the Gambler", defId: "core-004" },
  timmy: { cardName: "Tempo Timmy", defId: "core-011" },
  dfender: { cardName: "Big D-fender", defId: "core-001" },
  felinors: { cardName: "Duplicating Felinors", defId: "core-012" },
  shredder: { cardName: "Jlockeed Shredder-10", defId: "core-013" },
  silas: { cardName: "Silly Silas", defId: "core-052" },
  zoomerbin: { cardName: "Zoomerbin Oomen", defId: "core-067" },
  drakebreeder: { cardName: "Drake Breeder", defId: "vainglorious-049" },
  jazakus: { cardName: "Jazakus", defId: "meditativeplus-016" },
  jlease: { cardName: "J-lease J-Jungle EX-plorer", defId: "classicplus-075" },
  pancake: { cardName: "The Mother Pancake", defId: "classicplus-012" },
  zephrys: { cardName: "Zephrys", defId: "core-097" },
  freshjack: { cardName: "xxFreshJack", defId: "stinkyscape-109" },
  yates: { cardName: "Yates", defId: "vainglorious-069" },
  wagtoggle: { cardName: "King Wagtoggle", defId: "classic-085" },
  ky: { cardName: "KY's Private Tutor", defId: "core-051" },
  yile: { cardName: "Yile, Acceleration Supremacist", defId: "felinorsvshumans-074" },
};

describe("R641 the portrait roster", () => {
  it("R641 every one of PORTRAIT_IDS resolve to a real catalog card def, by name", () => {
    expect(Object.keys(portraitDefs()).sort()).toEqual([...PORTRAIT_IDS].sort());

    for (const id of PORTRAIT_IDS) {
      const { defId, def } = portraitDefs()[id];
      expect(def.name, id).toBe(PORTRAITS[id].cardName);
      // And the resolution is a catalog entry — the same object the Almanac would draw.
      expect(catalog[defId]?.name, `${id} -> ${defId}`).toBe(def.name);
    }
  });

  it("R641 the roster maps to its issues' cards, each portrait its own card", () => {
    const seen = new Set<string>();
    for (const id of PORTRAIT_IDS) {
      const { defId, def } = portraitDefs()[id];
      const expected = ROSTER[id];
      expect(def.name, id).toBe(expected.cardName);
      expect(defId, id).toBe(expected.defId);
      expect(seen.has(defId), `two portraits share ${defId}`).toBe(false);
      seen.add(defId);
    }
  });

  it("R641 portraitOrDefault reads a null column and an unknown id as vanilla", () => {
    for (const raw of [null, undefined, "", "nobody", "MR. VANILLA", "vanilla "]) {
      expect(portraitOrDefault(raw), JSON.stringify(raw)).toBe("vanilla");
    }
    for (const id of PORTRAIT_IDS) {
      expect(portraitOrDefault(id), id).toBe(id);
    }
  });
});
