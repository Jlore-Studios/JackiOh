// R3045000, R9157000: how a fused definition is read for how its card looks (fused.ts).

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef, CardDefs } from "@jackioh/shared";

import { docked, fusedDef, fusedInto } from "../test/fixtures.ts";
import { DORMANT_STARSHIP_ID, fusedParts, identityOf, pastVersionOf } from "./fused.ts";
import { artSubjectOf } from "./art/fusedArt.ts";
import { flavorOf } from "./flavor.ts";
import { lookIdOf } from "./lookOf.ts";
import { def } from "../test/catalog.ts";

const BEAM = "stinkyscape-050";
const MINER = "stinkyscape-063";
const HOST = "core-020";

/** A resolver that knows the catalog and the fusions given. */
function resolver(...fused: readonly CardDef[]): (id: string) => CardDef | undefined {
  const defs: CardDefs = { ...CATALOG, ...Object.fromEntries(fused.map((fusion) => [fusion.id, fusion])) };
  return (id) => defs[id];
}

describe("R9534002: a past version's look", () => {
  const PAST = `${HOST}@v0.6.7b`;

  it("R9534002 a past version, alone or fused into, wears its card's picture and flavor", () => {
    for (const id of [PAST, `t-3:${BEAM}+${PAST}*!`]) {
      expect(identityOf(id)).toBe(HOST);
      expect(pastVersionOf(id)).toBe("v0.6.7b");
      const subject = artSubjectOf({ defId: id, name: "An older name", tags: [] }, resolver());
      expect(subject).toEqual({ defId: HOST, name: def(HOST).name, tags: def(HOST).tags });
    }
    expect(lookIdOf(PAST)).toBe(HOST);
    expect(flavorOf({ id: PAST }, CATALOG)).toBe(def(HOST).flavor);
  });

  it("R9534002 a current card, and cards fused together, are no past version", () => {
    expect(pastVersionOf(HOST)).toBeNull();
    expect(pastVersionOf(`t-1:${BEAM}+${PAST}`)).toBeNull();
    expect(identityOf(`t-1:${BEAM}+${PAST}`)).toBe(`t-1:${BEAM}+${PAST}`);
  });
});

describe("R3045000: a fused definition's parts", () => {
  it("R3045000 the Dormant Starship's id is the catalog's", () => {
    expect(def(DORMANT_STARSHIP_ID).name).toBe("Dormant Starship");
  });

  it("R3045000 a card that is no fusion is its own part, known or not", () => {
    expect(fusedParts(HOST, resolver())).toEqual([HOST]);
    expect(fusedParts("core-999", resolver())).toEqual(["core-999"]);
  });

  it("R3045000 a fusion lists its ingredients in order, as its definition does", () => {
    const equipped = fusedInto([def(BEAM), def(HOST)]);
    expect(fusedParts(equipped.id, resolver(equipped))).toEqual([BEAM, HOST]);
  });

  it("R3045000 a fusion of fusions is walked to its leaves, from the definitions or from the ids they spell", () => {
    const inner = fusedInto([def(BEAM), def(HOST)], 1);
    const outer = fusedInto([def(MINER), inner], 2);
    expect(outer.id).toBe(`t-2:${MINER}+(${inner.id})!`);
    expect(fusedParts(outer.id, resolver(inner, outer))).toEqual([MINER, BEAM, HOST]);
    // The view carries the definition a card names, not the ones inside it (R243): the id spells the rest.
    expect(fusedParts(outer.id, resolver(outer))).toEqual([MINER, BEAM, HOST]);
    const twice = fusedInto([def(BEAM), outer], 3);
    expect(fusedParts(twice.id, resolver(twice))).toEqual([BEAM, MINER, BEAM, HOST]);
  });

  it("R3045000 a Radiant mark on a spelled ingredient is not part of its id", () => {
    const bare: CardDef = { ...fusedDef([def(BEAM), def(HOST)], 4) };
    delete bare.ingredients;
    expect(fusedParts(`t-4:${BEAM}*+${HOST}`, resolver())).toEqual([BEAM, HOST]);
    expect(fusedParts(`t-5:${MINER}+(t-4:${BEAM}*+${HOST}!)*!`, resolver())).toEqual([MINER, BEAM, HOST]);
    expect(fusedParts(bare.id, resolver(bare))).toEqual([BEAM, HOST]);
  });

  it("R3045000 a digest id (R468) hides what it fuses, unless its definition is held", () => {
    const digest = "t-6:#0123456789abcdef";
    expect(fusedParts(digest, resolver())).toBeNull();
    const held: CardDef = { ...fusedDef([def(BEAM), def(HOST)], 6), id: digest };
    expect(fusedParts(digest, resolver(held))).toEqual([BEAM, HOST]);
    // And one hidden inside a fusion hides the whole list, since its place in it is unknown.
    const outer: CardDef = { ...fusedDef([def(MINER), def(HOST)], 7), ingredients: [{ defId: MINER }, { defId: digest }] };
    expect(fusedParts(outer.id, resolver(outer))).toBeNull();
  });

  it("R3045000 a definition that lists itself ends the walk", () => {
    const loop: CardDef = { ...fusedDef([def(BEAM), def(HOST)], 8), id: "t-8:loop", ingredients: [{ defId: "t-8:loop" }, { defId: HOST }] };
    expect(fusedParts(loop.id, resolver(loop))).toBeNull();
  });
});

describe("R3558003 a filled Smoothie", () => {
  it("R3558003 a filled card lists what is inside it, the card filled last", () => {
    // A Smoothie filled with two Fruits fuses as [fruit, fruit, smoothie]: the picks, then the
    // kept card (`effects::fuse_random_into` with `into`).
    const filled = fusedDef([def(BEAM), def(HOST), def(MINER)], 9);
    expect(fusedParts(filled.id, resolver(filled))).toEqual([BEAM, HOST, MINER]);
  });
});

describe("R9157000: the card a fusion still is", () => {
  const hull = def(DORMANT_STARSHIP_ID);

  it("R9157000 the card the others were fused into, at any depth and on either face, read off the id alone", () => {
    const equipped = fusedInto([def(BEAM), def(HOST)], 1);
    expect(identityOf(equipped.id)).toBe(HOST);
    expect(identityOf(fusedInto([def(MINER), equipped], 2).id)).toBe(HOST);
    expect(identityOf(docked([docked([hull, def(MINER)], 1), def(BEAM)], 2).id)).toBe(DORMANT_STARSHIP_ID);
    expect(identityOf(`t-3:${BEAM}+(t-2:${MINER}+${HOST}*!)*!`)).toBe(HOST);
  });

  it("R9157000 a digest names it after its mark (R468)", () => {
    expect(identityOf(`t-6:#0123456789abcdef!${HOST}`)).toBe(HOST);
    expect(identityOf("t-6:#0123456789abcdef")).toBe("t-6:#0123456789abcdef");
  });

  it("R9157001 cards fused together are no other card, and stay themselves with a card fused into them", () => {
    const pair = fusedDef([def(BEAM), def(HOST)], 1);
    expect(identityOf(pair.id)).toBe(pair.id);
    expect(identityOf(fusedInto([def(MINER), pair], 2).id)).toBe(pair.id);
    expect(identityOf(HOST)).toBe(HOST);
    expect(identityOf("core-999")).toBe("core-999");
  });
});
