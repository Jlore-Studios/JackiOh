// R9249053: a Battlegrounds rewrite wears its original's picture, sounds, effects and flavour line.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import flavourJson from "@jackioh/cards/flavour.json";

import { CARD_AUDIO, MUSIC_CARDS } from "../audio/soundTables.ts";
import { hookFor, voiceKey } from "../audio/voiceData.ts";
import { FX_CARD_TABLE } from "../fx/cards/tables.ts";
import { fullScreenArtId } from "./art/fusedArt.ts";
import { flavourFor } from "./flavour.ts";
import { lookEntries, lookIdOf } from "./lookOf.ts";

const DUMMY = "battlegrounds-001";
const REWRITES = Object.values(CATALOG).filter((def) => def.lookOf !== undefined);

describe("R9249053 a Battlegrounds rewrite's look", () => {
  it("R9249053 is the card its `lookOf` names, and every other card's is its own", () => {
    expect(lookIdOf(DUMMY)).toBe("felinorsvshumans-120");
    expect(lookIdOf("core-001")).toBe("core-001");
    expect(lookIdOf("nobody")).toBe("nobody");
    expect(fullScreenArtId(DUMMY, null)).toBe("felinorsvshumans-120");
  });

  it("R9249053 gives every rewrite its original's effects, sounds, recordings, music and flavour line", () => {
    const { "//": _generated, ...sidecar } = flavourJson;
    expect(REWRITES.length).toBeGreaterThan(0);
    for (const { id, lookOf } of REWRITES) {
      const original = lookOf ?? "";
      expect(FX_CARD_TABLE.get(id), id).toBe(FX_CARD_TABLE.get(original));
      expect(FX_CARD_TABLE.get(id), id).toBeDefined();
      expect(CARD_AUDIO.cards[id], id).toBe(CARD_AUDIO.cards[original]);
      expect(CARD_AUDIO.cards[id], id).toBeDefined();
      expect(MUSIC_CARDS[id], id).toBe(MUSIC_CARDS[original]);
      expect(voiceKey(id, "death"), id).toBe(voiceKey(original, "death"));
      expect(flavourFor(id, sidecar), id).toEqual(flavourFor(original, sidecar));
      expect(flavourFor(id, sidecar), id).not.toBeNull();
    }
    expect(hookFor(CARD_AUDIO, DUMMY, "play")).not.toBeNull();
  });

  it("R9249053 a card with an entry of its own keeps it, and one whose original has none has none", () => {
    const own = new Map([["a", 1], ["b", 2]]);
    const defs = { a: {}, b: { lookOf: "a" }, c: { lookOf: "a" }, d: { lookOf: "e" } };
    expect(lookEntries(defs, (id) => own.get(id))).toEqual([["a", 1], ["b", 2], ["c", 1]]);
  });
});
