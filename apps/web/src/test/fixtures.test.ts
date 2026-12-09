// #6181: keyword-visuals.cy.tsx kept its own copy of `keywordOf`, which built Crit as `{ kind: "Crit" }` after
// R5865000 gave Crit a number, and the engine's `face` call refused it ("missing field `n`"). Component specs run
// only in the daily super run, so no pull request saw it. The web's tests and the component specs now share the
// one `keywordOf` in test/fixtures.ts, and this test holds it to the engine on every pull request.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, UNPRINTED_KEYWORD_KINDS, type Keyword, type KeywordKind } from "@jackioh/shared";

import { faceModel } from "../cards/model.ts";
import { keywordOf } from "./fixtures.ts";

/** A card that prints no full art: the face call keyword-visuals.cy.tsx makes. */
const DEF_ID = "core-002";

const ALL_KINDS: readonly KeywordKind[] = [...KEYWORD_KINDS, ...UNPRINTED_KEYWORD_KINDS];

function faceWith(keywords: Keyword[]): unknown {
  return faceModel({ defId: DEF_ID, def: CATALOG[DEF_ID], radiant: false, live: { attack: 3, health: 4, maxHealth: 4, keywords } });
}

describe("#6181 keywordOf builds a keyword the engine takes, for every kind", () => {
  it("#6181 the engine's face call takes keywordOf of every keyword kind, alone and all at once", () => {
    for (const kind of ALL_KINDS) {
      expect(() => faceWith([keywordOf(kind)]), kind).not.toThrow();
    }
    expect(() => faceWith(ALL_KINDS.map((kind) => keywordOf(kind)))).not.toThrow();
  });

  it("#6181 a numbered kind carries the n it is given, and an unnumbered one none", () => {
    expect(keywordOf("Crit", 3)).toEqual({ kind: "Crit", n: 3 });
    expect(keywordOf("Armor")).toEqual({ kind: "Armor", n: 2 });
    expect(keywordOf("Taunt", 3)).toEqual({ kind: "Taunt" });
    expect(keywordOf("Temporary")).toEqual({ kind: "Temporary" });
  });

  it("#6181 the probe catches the mistake: Crit with no n is refused", () => {
    expect(() => faceWith([{ kind: "Crit" } as Keyword])).toThrow(/missing field `n`/);
  });
});
