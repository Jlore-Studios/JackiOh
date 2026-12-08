// R2118000 (issue #5856): the Ctrl+K menu's filter folds the query and every label through `foldForSearch`, as the
// card searches do, so a name is found whichever apostrophe or accent it is typed with.

import { describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef, CardDefs } from "@jackioh/shared";

import { commandEntries, matchesQuery } from "./commandEntries.ts";

const base = CATALOG["core-001"];
if (base === undefined) throw new Error("the catalog has no core-001");

/** A card of a shipped set under `name`, so the Almanac's shelf lists it whatever set the real one is in. */
const named = (id: string, name: string): CardDef => ({ ...base, id, name });
const MONTANA = named("fold-montana", "Montaña Giant");
const JLOCKEED = named("fold-jlockeed", "Jlockeed’s Forever War");
const HANZI = named("fold-hanzi", "蘑菇巨人");
const CARDS: CardDefs = { ...CATALOG, [MONTANA.id]: MONTANA, [JLOCKEED.id]: JLOCKEED, [HANZI.id]: HANZI };

/** The labels the menu lists for `query`: the catalog's own card of that name, if its set ships, lists as well. */
const found = (query: string): string[] => commandEntries(query, CARDS).map((entry) => entry.label);

describe("R2118000 the command menu's filter ignores accents and the apostrophe's style (#5856)", () => {
  it("R2118000 lists Montaña Giant for montana", () => {
    expect(found("montana")).toContain(MONTANA.name);
    expect(found("MONTAÑA giant")).toContain(MONTANA.name);
  });

  it("R2118000 lists Jlockeed’s Forever War for jlockeed's typed with U+0027", () => {
    expect(found("jlockeed's forever")).toContain(JLOCKEED.name);
    expect(found("jlockeed’s war")).toContain(JLOCKEED.name);
  });

  it("R2118000 a Chinese query still finds a Chinese label, and every word must still match", () => {
    expect(found("巨人")).toContain(HANZI.name);
    expect(matchesQuery("蘑菇巨人", "蘑菇 巨人")).toBe(true);
    expect(matchesQuery("Montaña Giant", "montana dwarf")).toBe(false);
  });
});
